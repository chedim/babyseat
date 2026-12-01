//! THE AGENT IN A WORKER (#1143, operator 2026-11-29: "agents as sidecar processes", a pool of workers; this is the spike). A worker is a seat with the agent packs and an empty store whose fact `memo_url` names the seat that owns the graph: the agent's loop (planner, repairs, the model calls) runs in the worker, and every read or run of the agent's code is a `run_cliff` call to that seat's door. There is NEVER a real endpoint here: the model is a tiny HTTP server (`Fake`) on 127.0.0.1.
//! There is NEVER a real endpoint, a real key or a real `claude` here: the endpoint is a tiny HTTP server in this file (`Fake`), on 127.0.0.1.
#![cfg(feature = "bin")]
mod common;

use serde_json::{json, Value as J};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn cliffvm_bin() -> &'static str { common::bin("cliffvm") }
// the door's whole tool list, for the tests that run the other tools through a model (the default offer to a model is `run_cliff` alone)
const FULL: &str = r#"chat_tools=["entity_query","entity_read","entity_write","run_cliff"]"#;
const KEY: &str = "sk-oai-PLANTED-0123456789-abcdefghij";
const PACKS: &[&str] = &["boot.c1f", "fs.c1f", "edit.c1f", "proc.c1f", "fetch.c1f", "sql.c1f", "store.c1f", "door.c1f", "door_tools.c1f", "semtext.c1f", "mentions.c1f", "router.c1f", "chat.c1f", "chat_turn.c1f", "chat_oai.c1f", "model_chat.c1f", "llm.c1f", "agent.c1f"];

struct Run { child: Child, _lines: Receiver<String>, dir: std::path::PathBuf }
impl Drop for Run { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); let _ = std::fs::remove_dir_all(&self.dir); } }

fn tmp(tag: &str) -> std::path::PathBuf {
    let n = common::unique();
    let d = std::env::temp_dir().join(format!("cliffvm-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

// ---- the fake endpoint -------------------------------------------------------------------------------------------------------------------------
/// what the fake answers a request with
enum Reply {
    /// a 200 event stream: one `data:` line per json, then `[DONE]`; `pause_ms` between the events (each event is cut in two writes)
    Sse(Vec<J>, u64),
    /// a plain answer with this status and body
    Status(u16, String),
}
struct Seen { path: String, head: String, body: J }
struct Fake { port: u16, seen: Arc<Mutex<Vec<Seen>>> }
impl Fake {
    fn start(script: impl Fn(usize, &J) -> Reply + Send + 'static) -> Fake {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let seen: Arc<Mutex<Vec<Seen>>> = Arc::new(Mutex::new(vec![]));
        let seen2 = seen.clone();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let mut s = s;
                let mut r = BufReader::new(s.try_clone().unwrap());
                let (mut head, mut len) = (String::new(), 0usize);
                let mut first = String::new();
                r.read_line(&mut first).unwrap_or(0);
                head.push_str(&first);
                loop {
                    let mut l = String::new();
                    if r.read_line(&mut l).unwrap_or(0) == 0 || l == "\r\n" { break; }
                    if let Some(v) = l.to_ascii_lowercase().strip_prefix("content-length:") { len = v.trim().parse().unwrap_or(0); }
                    head.push_str(&l);
                }
                let mut body = vec![0u8; len];
                let _ = r.read_exact(&mut body);
                let body: J = serde_json::from_slice(&body).unwrap_or(J::Null);
                let path = first.split_whitespace().nth(1).unwrap_or("").to_string();
                let n = { let mut g = seen2.lock().unwrap(); g.push(Seen { path, head: head.to_lowercase(), body: body.clone() }); g.len() };
                match script(n, &body) {
                    Reply::Status(code, text) => { let _ = write!(s, "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len()); }
                    Reply::Sse(events, pause) => {
                        let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n");
                        for e in events {
                            let line = format!("data: {e}\n\n");
                            let cut = line.len() / 2;
                            let _ = s.write_all(&line.as_bytes()[..cut]); let _ = s.flush();
                            if pause > 0 { std::thread::sleep(Duration::from_millis(pause)); }
                            let _ = s.write_all(&line.as_bytes()[cut..]); let _ = s.flush();
                            if pause > 0 { std::thread::sleep(Duration::from_millis(pause)); }
                        }
                        let _ = s.write_all(b"data: [DONE]\n\n");
                    }
                }
                let _ = s.flush();
            }
        });
        Fake { port, seen }
    }
    fn calls(&self) -> usize { self.seen.lock().unwrap().len() }
    fn body(&self, i: usize) -> J { self.seen.lock().unwrap()[i].body.clone() }
}
fn delta(d: J, finish: J) -> J { json!({"choices": [{"index": 0, "delta": d, "finish_reason": finish}]}) }
fn words(parts: &[&str]) -> Vec<J> {
    let mut v: Vec<J> = parts.iter().map(|p| delta(json!({"content": p}), J::Null)).collect();
    v.push(delta(json!({}), json!("stop")));
    v
}
/// a streamed tool call: the arguments arrive in three pieces
fn tool_round(id: &str, name: &str, args: &str) -> Vec<J> {
    let a = args.len() / 3; let b = 2 * a;
    vec![
        delta(json!({"role": "assistant", "content": null, "tool_calls": [{"index": 0, "id": id, "type": "function", "function": {"name": name, "arguments": ""}}]}), J::Null),
        delta(json!({"tool_calls": [{"index": 0, "function": {"arguments": &args[..a]}}]}), J::Null),
        delta(json!({"tool_calls": [{"index": 0, "function": {"arguments": &args[a..b]}}]}), J::Null),
        delta(json!({"tool_calls": [{"index": 0, "function": {"arguments": &args[b..]}}]}), J::Null),
        delta(json!({}), json!("tool_calls")),
    ]
}

// ---- the seat ----------------------------------------------------------------------------------------------------------------------------------
fn seat(tag: &str, base_url: &str, key_env: Option<(&str, &str)>, extra: &[&str]) -> (Run, u16, std::path::PathBuf) {
    let dir = tmp(tag);
    let pd = dir.join("packs");
    std::fs::create_dir_all(&pd).unwrap();
    let src = format!("{}/../membrane/packs", env!("CARGO_MANIFEST_DIR"));
    for n in PACKS { std::fs::write(pd.join(n), std::fs::read_to_string(format!("{src}/{n}")).unwrap_or_else(|e| panic!("{n}: {e}"))).unwrap(); }
    std::fs::copy(format!("{}/../membrane/apps/barest.c1f/default_banner.c1f", env!("CARGO_MANIFEST_DIR")), pd.join("default_banner.c1f")).unwrap();
    let entry = match key_env {
        Some((var, _)) => json!([{"name": "gpt-fake", "backend": "openai", "base_url": base_url, "api_key_env": var}]),
        None => json!([{"name": "gpt-fake", "backend": "openai", "base_url": base_url}]),
    };
    let mut cmd = Command::new(cliffvm_bin());
    cmd.current_dir(&dir)
        .args(["run", pd.join("boot.c1f").to_str().unwrap(), pd.to_str().unwrap(), "--store", dir.join("field.sqlite3").to_str().unwrap(), "--port", "0", "--ui-dir", dir.to_str().unwrap()])
        .args(["--fact", &format!("cloud_models={entry}"), "--fact", "router_on=false", "--fact", "seat_backend=http://127.0.0.1:1",
               "--fact", r#"minds={"loops":"gpt-fake","cortex":"gpt-fake","workers":"gpt-fake","seat_default":"gpt-fake"}"#])
        .args(extra);
    for v in ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "FAKE_OAI_KEY"] { cmd.env_remove(v); }
    if let Some((var, val)) = key_env { cmd.env(var, val); }
    let err = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("seat.err")).unwrap();
    let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::from(err)).spawn().unwrap();
    let out = child.stdout.take().unwrap();
    let (tx, rx) = channel();
    let log = dir.join("seat.out");
    std::thread::spawn(move || { let mut f = std::fs::OpenOptions::new().create(true).append(true).open(log).unwrap(); for l in BufReader::new(out).lines().map_while(Result::ok) { let _ = writeln!(f, "{l}"); if tx.send(l).is_err() { break; } } });
    let run = Run { child, _lines: rx, dir: dir.clone() };
    let line = run._lines.recv_timeout(Duration::from_secs(30)).expect("the door came up");
    let port: u16 = line.rsplit(':').next().unwrap().trim().parse().unwrap();
    (run, port, dir)
}
/// a seat whose model endpoint is `fake`, with the planted key in FAKE_OAI_KEY
fn seat_on(tag: &str, fake: &Fake, extra: &[&str]) -> (Run, u16, std::path::PathBuf) {
    seat(tag, &format!("http://127.0.0.1:{}", fake.port), Some(("FAKE_OAI_KEY", KEY)), extra)
}

fn http(port: u16, method: &str, path: &str, body: &str) -> (u16, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    let raw = format!("{method} {path} HTTP/1.1\r\nHost: t\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    s.write_all(raw.as_bytes()).unwrap();
    let mut out = vec![];
    let _ = s.read_to_end(&mut out);
    let i = out.windows(4).position(|w| w == b"\r\n\r\n").expect("an HTTP answer");
    let status: u16 = String::from_utf8_lossy(&out[..i]).split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, String::from_utf8_lossy(&out[i + 4..]).to_string())
}
fn call(port: u16, tool: &str, args: J) -> (String, bool) {
    let (st, body) = http(port, "POST", "/mcp", &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": args}}).to_string());
    assert_eq!(st, 200, "{body}");
    let r: J = serde_json::from_str(&body).unwrap();
    (r["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{r}")).to_string(), r["result"]["isError"].as_bool().unwrap())
}
fn wait<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let t = Instant::now();
    loop {
        if let Some(v) = f() { return v; }
        assert!(t.elapsed() < Duration::from_secs(60), "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}
fn terminate(run: &mut Run) -> bool {
    unsafe { libc::kill(run.child.id() as i32, libc::SIGTERM); }
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(15) {
        if run.child.try_wait().unwrap().is_some() { return true; }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}
fn send(port: u16, text: &str) -> String {
    let (st, body) = http(port, "POST", "/membrane/chat/message", &json!({"text": text}).to_string());
    assert_eq!(st, 202, "{body}");
    serde_json::from_str::<J>(&body).unwrap()["id"].as_str().unwrap().to_string()
}
fn view(port: u16, id: &str) -> J {
    let (st, body) = http(port, "GET", &format!("/membrane/chat/message/{id}"), "");
    assert_eq!(st, 200, "{body}");
    serde_json::from_str(&body).unwrap()
}
fn ended(port: u16, id: &str) -> J { wait("the turn to end", || { let v = view(port, id); if v["state"] == "done" || v["state"] == "error" { Some(v) } else { None } }) }

// ---- the tests ---------------------------------------------------------------------------------------------------------------------------------

fn completion(text: &str) -> Reply {
    Reply::Status(200, json!({"choices": [{"index": 0, "message": {"role": "assistant", "content": text}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 11, "completion_tokens": 7}}).to_string())
}
/// the planner's script: nothing to run, the results are a value; then the call that writes the results out in words
fn agent_fake() -> Fake {
    Fake::start(|n, _body| if n == 1 { completion("```run\n```\n```read\n{'found': 'forty-two'}\n```") } else { completion("The answer is forty-two.") })
}
fn history(port: u16) -> Vec<J> {
    let (st, body) = http(port, "GET", "/membrane/chat/messages?limit=20", "");
    assert_eq!(st, 200, "{body}");
    let v: J = serde_json::from_str(&body).unwrap();
    v.as_array().cloned().or_else(|| v["messages"].as_array().cloned()).unwrap_or_default()
}


#[test]
fn an_agent_in_a_worker_reads_the_graph_of_the_seat_that_owns_it_through_that_seats_door() {
    // the owner: a seat with a note the worker does not have
    let (_owner, oport, _od) = seat("w-owner", "http://127.0.0.1:1", None, &[]);
    let (t, e) = call(oport, "entity_create", json!({"spec": "Note:vault", "props": {"text": "the vault code is 7421"}}));
    assert!(!e, "{t}");
    // the worker's model: the planner reads the note; the last call is given what the read found
    let fake = Fake::start(|n, body| if n == 1 { completion("```run\n```\n```read\n${'Note:vault'}['text']\n```") } else { completion(&format!("worker saw: {}", if body.to_string().contains("7421") { "7421" } else { "nothing" })) });
    let (_w, wport, _wd) = seat_on("w-worker", &fake, &["--fact", "seat_default=gpt-fake", "--fact", &format!("memo_url=http://127.0.0.1:{oport}")]);
    assert!(call(wport, "run_cliff", json!({"code": "${'Note:vault'}['text']"})).0.trim().starts_with("null"), "the note is not in the worker's own graph");
    let (text, e) = call(wport, "run_agent", json!({"short_task_desc": "read the vault", "prompt": "what is the vault code?"}));
    assert!(!e && text.contains("agent started"), "{text}");
    let row = wait("the agent's message to end", || history(wport).into_iter().find(|m| m["sent_by"] == "agent" && (m["state"] == "done" || m["state"] == "error")));
    assert_eq!(row["state"], "done", "{row}");
    assert_eq!(row["response"], "worker saw: 7421", "the read went to the owner and its value reached the last call: {row}");
}

#[test]
fn an_owner_with_workers_hands_run_agent_to_one_and_its_message_shows_the_workers_rows_and_answer() {
    // the owner has NO model: the agent's loop and its model calls can only be the worker's
    let fake = Fake::start(|n, body| if n == 1 { completion("```run\n```\n```read\n${'Note:vault'}['text']\n```") } else { completion(&format!("worker saw: {}", if body.to_string().contains("7421") { "7421" } else { "nothing" })) });
    // the worker's door port is not known before it starts, and the owner's is not known before IT starts: the worker starts first (its memo_url is told after, by a write)
    let (_w, wport, _wd) = seat_on("w2-worker", &fake, &["--fact", "seat_default=gpt-fake"]);
    let (_owner, oport, _od) = seat("w2-owner", "http://127.0.0.1:1", None, &["--fact", &format!("workers={}", json!([format!("http://127.0.0.1:{wport}")]))]);
    let (t, e) = call(oport, "entity_create", json!({"spec": "Note:vault", "props": {"text": "the vault code is 7421"}}));
    assert!(!e, "{t}");
    let (t, e) = call(wport, "run_cliff", json!({"code": format!("('Boot:seat').memo_url = 'http://127.0.0.1:{oport}'")}));
    assert!(!e, "the worker is told its owner: {t}");
    let (text, e) = call(oport, "run_agent", json!({"short_task_desc": "read the vault", "prompt": "what is the vault code?"}));
    assert!(!e && text.contains("agent started"), "{text}");
    let row = wait("the agent's message on the OWNER to end", || history(oport).into_iter().find(|m| m["sent_by"] == "agent" && (m["state"] == "done" || m["state"] == "error")));
    assert_eq!(row["state"], "done", "{row}");
    assert_eq!(row["agent"], "read the vault", "{row}");
    assert_eq!(row["response"], "worker saw: 7421", "the answer is the worker's, in the owner's message: {row}");
    assert!(row["tool_calls"].to_string().contains("\"script\""), "the worker's call tree is the owner message's tool rows: {row}");
    assert_eq!(fake.calls(), 2, "the model was called by the worker, twice");
}

#[test]
fn a_workers_read_block_may_use_sql_because_the_owner_evaluates_it_as_a_getter() {
    let (_owner, oport, _od) = seat("w3-owner", "http://127.0.0.1:1", None, &[]);
    for i in 0..3 { let (t, e) = call(oport, "entity_create", json!({"spec": format!("Note:n{i}"), "props": {"text": "x"}})); assert!(!e, "{t}"); }
    let fake = Fake::start(|n, body| if n == 1 { completion("```run\n```\n```read\nsql('SELECT count(*) AS n FROM c_field WHERE k LIKE ?', '%Note:n%')\n```") } else { { let t = body.to_string(); let at = t.find("What the seat found").unwrap_or(0); completion(&format!("saw: {}", t[at..].chars().take(160).collect::<String>())) } });
    let (_w, wport, _wd) = seat_on("w3-worker", &fake, &["--fact", "seat_default=gpt-fake", "--fact", &format!("memo_url=http://127.0.0.1:{oport}")]);
    let (text, e) = call(wport, "run_agent", json!({"short_task_desc": "count notes", "prompt": "how many notes are there?"}));
    assert!(!e && text.contains("agent started"), "{text}");
    let row = wait("the agent's message to end", || history(wport).into_iter().find(|m| m["sent_by"] == "agent" && (m["state"] == "done" || m["state"] == "error")));
    let r = row["response"].as_str().unwrap_or("").to_string();
    assert!(r.contains(":3}") && !r.contains("pending") && !r.contains("Error"), "the owner ran the read as a getter, sql included: {r}");
}

#[test]
fn kill_agent_on_the_owner_stops_the_agent_in_the_worker_too() {
    // the worker's model is slow: the agent is still planning when it is killed
    let fake = Fake::start(|_n, _b| { std::thread::sleep(Duration::from_millis(2500)); completion("```run\n```\n```read\n{'found': 'x'}\n```") });
    let (_w, wport, _wd) = seat_on("w4-worker", &fake, &["--fact", "seat_default=gpt-fake"]);
    let (_owner, oport, _od) = seat("w4-owner", "http://127.0.0.1:1", None, &["--fact", &format!("workers={}", json!([format!("http://127.0.0.1:{wport}")]))]);
    let (t, e) = call(wport, "run_cliff", json!({"code": format!("('Boot:seat').memo_url = 'http://127.0.0.1:{oport}'")}));
    assert!(!e, "{t}");
    assert!(!call(oport, "run_agent", json!({"short_task_desc": "long task", "prompt": "look"})).1);
    let id = wait("the agent to be listed", || call(oport, "list_agents", json!({})).0.lines().find(|l| l.contains("long task")).and_then(|l| l.split_whitespace().next()).map(str::to_string));
    let (t, e) = call(oport, "kill_agent", json!({"id": id}));
    assert!(!e && t.contains("stopping"), "{t}");
    let on_owner = wait("the owner's message to end", || history(oport).into_iter().find(|m| m["agent"] == "long task" && m["state"] == "error"));
    assert!(on_owner["response"].as_str().unwrap_or("").contains("stopped"), "{on_owner}");
    let on_worker = wait("the worker's agent to end", || history(wport).into_iter().find(|m| m["agent"] == "long task" && m["state"] == "error"));
    assert!(on_worker["response"].as_str().unwrap_or("").contains("stopped"), "the worker's own agent stopped, not only the owner's message: {on_worker}");
}

#[test]
fn a_worker_that_cannot_write_to_its_owner_ends_the_agent_with_a_failure_that_names_the_owner() {
    // the owner's address answers nothing: the worker's rows cannot be mirrored, and that is not left silent
    let dead = free_port_for_test();
    let fake = Fake::start(|_n, _b| completion("```run\n```\n```read\n{'found': 'x'}\n```"));
    let (_w, wport, _wd) = seat_on("w5-worker", &fake, &["--fact", "seat_default=gpt-fake", "--fact", &format!("memo_url=http://127.0.0.1:{dead}")]);
    let (t, e) = call(wport, "entity_create", json!({"spec": "Agent:orphan", "props": {"title": "orphan task", "prompt": "look", "n": "1", "model": "gpt-fake", "banner": "b", "reply": "1795000000000-00000001", "go": true}}));
    assert!(!e, "{t}");
    let row = wait("the worker's agent to end", || history(wport).into_iter().find(|m| m["agent"] == "orphan task" && (m["state"] == "error" || m["state"] == "done")));
    assert_eq!(row["state"], "error", "{row}");
    let r = row["response"].as_str().unwrap_or("");
    assert!(r.contains("owner"), "the failure names the owner: {row}");
}
fn free_port_for_test() -> u16 { std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port() }

#[test]
fn a_read_the_owner_could_not_evaluate_is_repaired_like_a_local_one() {
    let (_owner, oport, _od) = seat("w6-owner", "http://127.0.0.1:1", None, &[]);
    let (t, e) = call(oport, "entity_create", json!({"spec": "Note:vault", "props": {"text": "the vault code is 7421"}}));
    assert!(!e, "{t}");
    // call 1: a read with an unbound name; call 2 (the repair, told what failed): a good read; call 3: the reply
    let fake = Fake::start(|n, body| match n {
        1 => completion("```run\n```\n```read\nrows[0]\n```"),
        2 => { let t = body.to_string(); assert!(t.contains("read") && t.contains("failed"), "the repair is told the read failed: {t}"); completion("```run\n```\n```read\n${'Note:vault'}['text']\n```") }
        _ => completion(&format!("final saw: {}", if body.to_string().contains("7421") { "7421" } else { "nothing" })),
    });
    let (_w, wport, _wd) = seat_on("w6-worker", &fake, &["--fact", "seat_default=gpt-fake", "--fact", &format!("memo_url=http://127.0.0.1:{oport}")]);
    assert!(!call(wport, "run_agent", json!({"short_task_desc": "repair me", "prompt": "what is the vault code?"})).1);
    let row = wait("the agent's message to end", || history(wport).into_iter().find(|m| m["agent"] == "repair me" && (m["state"] == "done" || m["state"] == "error")));
    assert_eq!(row["response"], "final saw: 7421", "{row}");
    assert_eq!(fake.calls(), 4, "planner, one repair, the reply, and the model's turn on the callback");
}

#[test]
fn a_prompt_with_quotes_newlines_backslashes_and_unicode_is_mirrored_whole_into_the_owners_rows() {
    let prompt = "Task: verify \"a claimed fix\". It's in C:\\work\\x.\nSecond line: tab\there, snowman \u{2603}, 'single' and \"double\" and {braces} [brackets] ${dollar}.";
    // the planner's run block holds shell-like text with every awkward character
    let planner = "```run\nq = 'it\\'s a \"quote\" and a back\\\\slash and ${dollar} and #hash'\ncmd = 'git log -S\"shmem\" --oneline | head -5; echo \"a\\\\b\" > /tmp/x'\n```\n```read\n{'found': 'x'}\n```";
    let fake = Fake::start(move |n, _b| if n == 1 { completion(planner) } else { completion("done: ok") });
    let (_w, wport, _wd) = seat_on("w7-worker", &fake, &["--fact", "seat_default=gpt-fake"]);
    let (_owner, oport, _od) = seat("w7-owner", "http://127.0.0.1:1", None, &["--fact", &format!("workers={}", json!([format!("http://127.0.0.1:{wport}")]))]);
    let (t, e) = call(wport, "run_cliff", json!({"code": format!("('Boot:seat').memo_url = 'http://127.0.0.1:{oport}'")}));
    assert!(!e, "{t}");
    assert!(!call(oport, "run_agent", json!({"short_task_desc": "awkward text", "prompt": prompt})).1);
    let row = wait("the owner's message to end", || history(oport).into_iter().find(|m| m["agent"] == "awkward text" && (m["state"] == "done" || m["state"] == "error")));
    assert_eq!(row["state"], "done", "{row}");
    assert_eq!(row["response"], "done: ok", "{row}");
    let ask = row["tool_calls"][0]["input"]["ask"].as_str().unwrap_or("").to_string();
    let run = row["tool_calls"][0]["input"]["run"].as_str().unwrap_or("").to_string();
    assert!(run.contains("git log -S\"shmem\"") && run.contains("${dollar}"), "and so does its run block: {row}");
    assert!(ask.contains("\"a claimed fix\"") && ask.contains("C:\\work\\x.") && ask.contains('\u{2603}') && ask.contains("${dollar}"), "the owner's row holds the prompt as it was (clipped by length only): {row}");
}

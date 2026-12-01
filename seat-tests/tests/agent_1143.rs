//! `run_agent {short_task_desc, prompt}` (#1143, operator 2026-11-29): a tool of the door that DETACHES recursive work from the flat chat turn that asked for it. The call answers at once; the work is a message of its own
//! (no person's words, no model turn: its `agent` is the short description, its turn `running` while the agent works, its tool rows the agent's call tree), and the agent's LAST call (the one that writes the results out in words)
//! becomes that message's answer. packs/agent.c1f; the model calls go through packs/llm.c1f (`membrane::llm.call`).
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
fn the_door_lists_run_agent_and_refuses_a_call_without_a_task_or_a_prompt() {
    let fake = agent_fake();
    let (_run, port, _d) = seat_on("agent-list", &fake, &["--fact", "seat_default=gpt-fake"]);
    let (st, body) = http(port, "POST", "/mcp", &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}).to_string());
    assert_eq!(st, 200, "{body}");
    assert!(body.contains("\"run_agent\""), "the door's tool list names run_agent: {body}");
    let (text, is_err) = call(port, "run_agent", json!({"short_task_desc": "", "prompt": "x"}));
    assert!(is_err && text.contains("run_agent needs"), "an empty task is refused and says what is needed: {text}");
    let (text, is_err) = call(port, "run_agent", json!({"short_task_desc": "t", "prompt": ""}));
    assert!(is_err && text.contains("run_agent needs"), "an empty prompt is refused: {text}");
    assert_eq!(fake.calls(), 0, "a refused call asks no model");
}

#[test]
fn a_run_agent_call_answers_at_once_and_the_agent_answers_in_a_message_of_its_own_under_its_title() {
    let fake = agent_fake();
    let (_run, port, _d) = seat_on("agent-run", &fake, &["--fact", "seat_default=gpt-fake"]);
    let (text, is_err) = call(port, "run_agent", json!({"short_task_desc": "find the answer", "prompt": "what is the answer to everything?"}));
    assert!(!is_err && text.contains("agent started"), "the call answers at once and says the agent started: {text}");
    let row = wait("the agent's message to end", || {
        history(port).into_iter().find(|m| m["sent_by"] == "agent" && (m["state"] == "done" || m["state"] == "error"))
    });
    assert_eq!(row["state"], "done", "{row}");
    assert_eq!(row["agent"], "find the answer", "the message carries the short description as its title: {row}");
    assert_eq!(row["response"], "The answer is forty-two.", "the agent's last call is the answer: {row}");
    assert_eq!(row["text"], "", "no person's words: {row}");
    let tools = row["tool_calls"].to_string();
    assert!(tools.contains("\"script\""), "the agent's call tree is the message's tool rows: {tools}");
    assert!(fake.calls() >= 2, "the planner call, then the call that writes the results out (the seat may also call the model back with the finished agent's answer)");
    let planner = fake.body(0).to_string();
    assert!(planner.contains("what is the answer to everything?"), "the planner is given the prompt: {planner}");
    let last = fake.body(1).to_string();
    assert!(last.contains("forty-two") && last.contains("what is the answer to everything?"), "the last call is given the prompt and the results: {last}");
}

#[test]
fn while_the_agent_works_its_message_is_running_under_its_title_with_its_steps_as_tool_rows() {
    // the call that writes the results out is held for two seconds: the message is seen mid-run
    let fake = Fake::start(|n, _b| if n == 1 { completion("```run\n```\n```read\n{'found': 'forty-two'}\n```") } else { std::thread::sleep(Duration::from_millis(2500)); completion("The answer is forty-two.") });
    let (_run, port, _d) = seat_on("agent-mid", &fake, &["--fact", "seat_default=gpt-fake"]);
    let (_t, is_err) = call(port, "run_agent", json!({"short_task_desc": "find the answer", "prompt": "what is the answer?"}));
    assert!(!is_err);
    let mid = wait("the agent's message to show its step", || {
        history(port).into_iter().find(|m| m["sent_by"] == "agent" && m["state"] == "running" && m["tool_calls"].to_string().contains("writing the reply"))
    });
    assert_eq!(mid["agent"], "find the answer", "{mid}");
    assert_eq!(mid["response"], J::Null, "no answer yet: {mid}");
    let done = wait("the agent's message to end", || history(port).into_iter().find(|m| m["sent_by"] == "agent" && m["state"] == "done"));
    assert_eq!(done["response"], "The answer is forty-two.", "{done}");
}

#[test]
fn any_number_of_agents_may_run_at_once() {
    // every model call is held for a while, so the agents stay running
    let fake = Fake::start(|_n, _b| { std::thread::sleep(Duration::from_millis(300)); completion("```run\n```\n```read\n{'found': 'x'}\n```") });
    let (_run, port, _d) = seat_on("agent-many", &fake, &["--fact", "seat_default=gpt-fake"]);
    for i in 0..7 {
        let (t, e) = call(port, "run_agent", json!({"short_task_desc": format!("task {i}"), "prompt": "look"}));
        assert!(!e && t.contains("agent started"), "agent {i}: {t}");
    }
    assert_eq!(history(port).iter().filter(|m| m["sent_by"] == "agent").count(), 7, "no limit");
}

#[test]
fn list_agents_shows_the_running_ones_and_kill_agent_stops_one() {
    let fake = Fake::start(|_n, _b| { std::thread::sleep(Duration::from_millis(2500)); completion("```run\n```\n```read\n{'found': 'x'}\n```") });
    let (_run, port, _d) = seat_on("agent-kill", &fake, &["--fact", "seat_default=gpt-fake"]);
    let (t, e) = call(port, "list_agents", json!({}));
    assert!(!e && t.contains("no agents"), "an empty list says so: {t}");
    for title in ["first task", "second task"] { assert!(!call(port, "run_agent", json!({"short_task_desc": title, "prompt": "look"})).1); }
    let (t, e) = call(port, "list_agents", json!({}));
    assert!(!e && t.contains("first task") && t.contains("second task") && t.contains("running"), "{t}");
    // the id is the first word of the line of the agent
    let id = t.lines().find(|l| l.contains("first task")).and_then(|l| l.split_whitespace().next()).unwrap().to_string();
    let (t, e) = call(port, "kill_agent", json!({"id": id}));
    assert!(!e && t.contains("stopping") && t.contains("first task"), "{t}");
    let killed = wait("the killed agent to end", || history(port).into_iter().find(|m| m["agent"] == "first task" && m["state"] == "error"));
    assert!(killed["response"].as_str().unwrap_or("").contains("stopped"), "{killed}");
    let (t, e) = call(port, "kill_agent", json!({"id": id}));
    assert!(e && t.contains("not running"), "a finished agent is told so: {t}");
    let (t, e) = call(port, "kill_agent", json!({"id": "1-1"}));
    assert!(e && t.contains("no agent"), "{t}");
    let (t, e) = call(port, "kill_agent", json!({}));
    assert!(e && t.contains("kill_agent needs"), "{t}");
}

#[test]
fn a_model_offered_only_run_agent_is_told_to_work_through_agents_and_one_that_also_has_run_cliff_is_not() {
    for (tools, only_agents) in [(r#"chat_tools=["run_agent"]"#, true), (r#"chat_tools=["run_cliff","run_agent"]"#, false)] {
        let fake = Fake::start(|_, _| Reply::Sse(words(&["ok"]), 0));
        let (_run, port, _d) = seat_on("agent-doctrine", &fake, &["--fact", tools]);
        let id = send(port, "hi");
        let v = ended(port, &id);
        assert_eq!(v["state"], "done", "{tools}: {v}");
        let b = fake.body(0);
        let sys = b["messages"][0]["content"].as_str().unwrap().to_string();
        assert_eq!(sys.contains("you work through agents"), only_agents, "{tools}: {sys}");
        let names: Vec<&str> = b["tools"].as_array().unwrap().iter().map(|t| t["function"]["name"].as_str().unwrap()).collect();
        assert_eq!(names, if only_agents { vec!["run_agent"] } else { vec!["run_cliff", "run_agent"] }, "{tools}");
    }
}

#[test]
fn the_last_call_gets_long_results_whole_and_is_told_when_they_were_cut() {
    for (len, cut) in [(9000usize, false), (80000usize, true)] {
        let blob = "a".repeat(len);
        let plan = format!("```run\n```\n```read\n{{'big': '{blob}'}}\n```");
        let fake = Fake::start(move |n, _b| if n == 1 { completion(&plan) } else { completion("The answer.") });
        let (_run, port, _d) = seat_on("agent-cut", &fake, &["--fact", "seat_default=gpt-fake"]);
        assert!(!call(port, "run_agent", json!({"short_task_desc": "big results", "prompt": "dump it"})).1);
        wait("the agent to end", || history(port).into_iter().find(|m| m["sent_by"] == "agent" && (m["state"] == "done" || m["state"] == "error")));
        let last = fake.body(1).to_string();
        assert!(last.contains(&"a".repeat(8000)), "{len}: the results reach the last call (a clip of 6000 hid the rest): {}", last.len());
        assert_eq!(last.contains("the results were cut"), cut, "{len}: the last call is told when, and only when, the results were cut");
        if cut { assert!(last.contains("80") && last.contains("characters"), "and says how much: {}", &last[last.len().saturating_sub(300)..]); }
    }
}

#[test]
fn a_read_block_that_asks_the_store_with_sql_gets_the_rows_when_they_arrive() {
    // the doctrine teaches `rows = sql(...)` then `None if rows == None else ...` in `read`: the first evaluation has no rows yet (None, the script waits), the rows come later and the value is the results
    let fake = Fake::start(|n, body| if n == 1 {
        completion("```run\n```\n```read\nrows = sql('SELECT k FROM c_field WHERE k LIKE ?', '%Note:q%')\nNone if rows == None else {'n': len(rows), 'first': rows[0]['k']}\n```")
    } else { let t = body.to_string(); completion(&format!("saw: {}", if t.contains("\\\"n\\\":3") || t.contains("'n': 3") { "three" } else { "something else" })) });
    let (_run, port, _d) = seat_on("agent-sql", &fake, &["--fact", "seat_default=gpt-fake"]);
    for i in 0..3 { let (t, e) = call(port, "entity_create", json!({"spec": format!("Note:q{i}"), "props": {"text": "x"}})); assert!(!e, "{t}"); }
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!call(port, "run_agent", json!({"short_task_desc": "count notes", "prompt": "how many notes?"})).1);
    let row = wait("the agent's message to end", || history(port).into_iter().find(|m| m["sent_by"] == "agent" && (m["state"] == "done" || m["state"] == "error")));
    assert_eq!(row["state"], "done", "{row}");
    assert_eq!(row["response"], "saw: three", "the read waited for the rows and the last call was given them: {row}");
}

#[test]
fn a_read_block_that_builds_a_dict_around_a_pending_query_waits_for_the_rows_instead_of_reporting_the_query_failed() {
    // Memo's agent 104 (2026-11-29): `{'query_ok': pins != None, ...}` was a complete dict while the sql had not answered: `query_ok` was false, the agent took it as its results and reported "the query failed"
    let fake = Fake::start(|n, body| if n == 1 {
        completion("```run\n```\n```read\npins = sql('SELECT k FROM c_field WHERE k LIKE ?', '%Note:p%')\nseat = ${'Note:p0'}['text']\n{'query_ok': pins != None, 'n': None if pins == None else len(pins), 'seat': seat}\n```")
    } else { let t = body.to_string(); completion(&format!("query_ok was {}", if t.contains("\\\"query_ok\\\":true") || t.contains("'query_ok': True") { "true" } else if t.contains("query_ok") { "false" } else { "missing" })) });
    let (_run, port, _d) = seat_on("agent-sql-dict", &fake, &["--fact", "seat_default=gpt-fake"]);
    for i in 0..2 { let (t, e) = call(port, "entity_create", json!({"spec": format!("Note:p{i}"), "props": {"text": "x"}})); assert!(!e, "{t}"); }
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!call(port, "run_agent", json!({"short_task_desc": "check query", "prompt": "did the query work?"})).1);
    let row = wait("the agent's message to end", || history(port).into_iter().find(|m| m["sent_by"] == "agent" && (m["state"] == "done" || m["state"] == "error")));
    assert_eq!(row["response"], "query_ok was true", "the agent waited for the rows: {row}");
}

#[test]
fn a_finished_agent_calls_the_model_back_with_a_message_from_the_seat_that_starts_a_turn() {
    // the planner, the call that writes the results out, then the model's own turn on the callback
    let fake = Fake::start(|n, _| match n {
        1 => completion("```run\n```\n```read\n{'found': 'forty-two'}\n```"),
        2 => completion("The answer is forty-two."),
        _ => Reply::Sse(words(&["Noted: the agent ", "found forty-two."]), 0),
    });
    let (_run, port, _d) = seat_on("agent-callback", &fake, &["--fact", "seat_default=gpt-fake"]);
    let (text, is_err) = call(port, "run_agent", json!({"short_task_desc": "find the answer", "prompt": "what is the answer to everything?"}));
    assert!(!is_err && text.contains("agent started"), "{text}");
    let cb = wait("the callback turn to end", || history(port).into_iter().find(|m| m["sent_by"] == "seat" && (m["state"] == "done" || m["state"] == "error")));
    assert_eq!(cb["state"], "done", "{cb}");
    let said = cb["text"].as_str().unwrap();
    assert!(said.contains("find the answer") && said.contains("forty-two"), "the message names the agent and carries its answer: {said}");
    assert_eq!(cb["response"], "Noted: the agent found forty-two.", "the model answers the callback in a turn of its own: {cb}");
    assert_eq!(fake.calls(), 3, "the planner, the results, and the model's turn on the callback");
    let turn = fake.body(2).to_string();
    assert!(turn.contains("find the answer") && turn.contains("forty-two"), "the model is shown which agent finished and what it found: {turn}");
}

#[test]
fn a_stopped_agent_does_not_call_the_model_back_and_one_that_ends_by_itself_does() {
    // two agent messages made by hand (a message and its turn), each ended by a write of the turn's state: the one the model stopped (`aborted`) is not called back, the other is
    let fake = Fake::start(|_, _| Reply::Sse(words(&["Noted."]), 0));
    let (_run, port, _d) = seat_on("agent-nocallback", &fake, &["--fact", "seat_default=gpt-fake"]);
    for (k, aborted) in [("1", true), ("2", false)] {
        let m = format!("membrane::Chat:main:message:1700000000{k}-00000001");
        let mut props = json!({"text": "", "sent_by": "agent", "agent": format!("agent {k}"), "parents": ["cls:chat", "cls:chatmessage"]});
        if aborted { props["aborted"] = json!(true); }
        let (t, e) = call(port, "entity_create", json!({"spec": m, "props": props}));
        assert!(!e, "{t}");
        let (t, e) = call(port, "entity_create", json!({"spec": format!("{m}:turn"), "props": {"message": m, "state": "running", "backend": "agent", "parents": ["cls:chat", "cls:chatturn"]}}));
        assert!(!e, "{t}");
        let (t, e) = call(port, "entity_update", json!({"spec": format!("{m}:turn"), "props": {"state": "done"}}));
        assert!(!e, "{t}");
        let (t, e) = call(port, "entity_create", json!({"spec": format!("{m}:turn:response"), "props": {"text": format!("result {k}")}}));
        assert!(!e, "{t}");
    }
    let cb = wait("the callback for the agent that ended by itself", || history(port).into_iter().find(|m| m["sent_by"] == "seat"));
    assert!(cb["text"].as_str().unwrap().contains("agent 2"), "the agent that ended by itself is called back: {cb}");
    std::thread::sleep(Duration::from_secs(2));
    let seat_msgs: Vec<J> = history(port).into_iter().filter(|m| m["sent_by"] == "seat").collect();
    assert!(seat_msgs.iter().all(|m| !m["text"].as_str().unwrap().contains("agent 1")), "the stopped agent is not: {seat_msgs:?}");
}

#[test]
fn a_finished_agent_callback_message_carries_its_semtext_body() {
    // Memo 2026-11-30: the callback message's body is a SemText written by packs/agent.c1f:299-300,
    // which needs `IMPORT semtext`. Read the SemText DIRECTLY (the history route returns no `body`).
    let fake = Fake::start(|n, _| match n {
        1 => completion("```run\n```\n```read\n{'found': 'forty-two'}\n```"),
        2 => completion("The answer is forty-two."),
        _ => Reply::Sse(words(&["Noted."]), 0),
    });
    let (_run, port, _d) = seat_on("agent-body", &fake, &["--fact", "seat_default=gpt-fake"]);
    assert!(!call(port, "run_agent", json!({"short_task_desc": "find the answer", "prompt": "what is the answer to everything?"})).1);
    let cb = wait("the seat's callback message", || history(port).into_iter().find(|m| m["sent_by"] == "seat"));
    let id = cb["id"].as_str().unwrap().to_string();
    let (body, berr) = call(port, "entity_read", json!({"spec": format!("membrane::Chat:main:message:{id}:body"), "props": ["mention", "text"]}));
    assert!(!berr, "{body}");
    assert!(body.contains("forty-two"), "the callback message's SemText must carry its words: {body}");
    assert!(body.contains("mention = True"), "and be mentioned: {body}");
}

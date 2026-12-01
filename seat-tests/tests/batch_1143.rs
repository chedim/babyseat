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
const PACKS: &[&str] = &["boot.c1f", "fs.c1f", "edit.c1f", "proc.c1f", "fetch.c1f", "sql.c1f", "store.c1f", "door.c1f", "door_tools.c1f", "semtext.c1f", "mentions.c1f", "router.c1f", "chat.c1f", "chat_turn.c1f", "chat_oai.c1f", "model_chat.c1f", "llm.c1f", "agent.c1f", "cron.c1f", "batch.c1f"];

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
/// the message ids a batch prompt introduced (the `===== <mid> =====` lines), in order, once each
fn mids(body: &J) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for m in body["messages"].as_array().cloned().unwrap_or_default() {
        for part in m["content"].as_str().unwrap_or("").split("===== ") {
            if let Some((mid, _)) = part.split_once(" =====") {
                if !mid.is_empty() && !mid.contains('\n') && !out.contains(&mid.to_string()) { out.push(mid.to_string()); }
            }
        }
    }
    out
}
/// the batch reply the fake gives: for every id it was asked about, an empty run and a fixed result
fn batch_reply(body: &J, val: &str) -> String {
    let mut s = String::new();
    for m in mids(body) { s.push_str(&format!("===== {m} =====\n```run\n```\n```read\n{{'seen': '{val}'}}\n```\n\n")); }
    if s.is_empty() { s = "```run\n```\n```read\n{'seen': 'none'}\n```".to_string(); }
    s
}

#[test]
fn a_person_message_is_answered_through_the_batch_in_one_batch_call_and_one_reply_call() {
    let fake = Fake::start(|n, body| if n == 1 { completion(&batch_reply(body, "batched")) } else { completion("the batched answer") });
    let (_run, port, _d) = seat_on("batch-one", &fake, &["--fact", "seat_default=gpt-fake", "--fact", "batch_chat=true"]);
    let id = send(port, "hello batch");
    let v = ended(port, &id);
    assert!(v["response"].as_str().unwrap_or("").contains("the batched answer"), "the reply from the script's results lands on the message: {v}");
    assert_eq!(fake.calls(), 2, "one call for the whole batch, one for the reply (not a tool loop per message)");
    assert!(fake.body(0).to_string().contains("hello batch"), "the batch call carries the message");
}

/// the chat's messages (the page's own list), newest first
fn history(port: u16) -> Vec<J> {
    let (st, body) = http(port, "GET", "/membrane/chat/messages?limit=20", "");
    assert_eq!(st, 200, "{body}");
    let v: J = serde_json::from_str(&body).unwrap();
    v.as_array().cloned().or_else(|| v["messages"].as_array().cloned()).unwrap_or_default()
}
/// the batch reply the fake gives: for every id it was asked about, THIS `run` and this `read`
fn batch_reply_run(body: &J, run: &str, read: &str) -> String {
    let mut s = String::new();
    for m in mids(body) { s.push_str(&format!("===== {m} =====\n```run\n{run}\n```\n```read\n{read}\n```\n\n")); }
    if s.is_empty() { s = format!("```run\n{run}\n```\n```read\n{read}\n```"); }
    s
}

#[test]
fn a_batched_script_does_the_work_itself_and_its_file_edit_lands() {
    let probe = std::env::temp_dir().join(format!("membrane-batch-edit-{}-{}.txt", std::process::id(), common::unique()));
    std::fs::write(&probe, "hello world\n").unwrap();
    let path = probe.to_string_lossy().to_string();
    let run = format!("('Edit:' + this.run + '-a').path = '{path}'\n('Edit:' + this.run + '-a').old = 'hello'\n('Edit:' + this.run + '-a').new = 'goodbye'\n('Edit:' + this.run + '-a').apply = {{'id': 'e1'}}");
    let read = "None if ${'Edit:' + this.run + '-a'}['status'] != 'applied' else {'edited': 'the file'}".to_string();
    let fake = Fake::start(move |n, body| if n == 1 { completion(&batch_reply_run(body, &run, &read)) } else { completion("the batch edited the file") });
    let (_run, port, _d) = seat_on("batch-work", &fake, &["--fact", "seat_default=gpt-fake", "--fact", "batch_chat=true"]);
    let id = send(port, "edit the file");
    let v = ended(port, &id);
    assert!(v["response"].as_str().unwrap_or("").contains("the batch edited the file"), "{v}");
    let after = std::fs::read_to_string(&probe).unwrap_or_default();
    let _ = std::fs::remove_file(&probe);
    assert_eq!(after, "goodbye world\n", "the batched script's `run` edited a real file");
}

#[test]
fn a_batched_script_can_start_an_agent() {
    let run = "('Agent:' + this.run + '-a') = Agent(title: 'probe agent', prompt: 'say done', n: this.run, model: this.model, banner: ${this.scr}['ban'])";
    let go = "('Agent:' + this.run + '-a').go = True";
    let code = format!("{run}\n{go}");
    let fake = Fake::start(move |n, body| match n {
        1 => completion(&batch_reply_run(body, &code, "{'started': 'probe agent'}")),
        2 => completion("started an agent"),
        3 => completion("```run\n```\n```read\n{'ok': 1}\n```"),
        _ => completion("the agent is done"),
    });
    let (_run, port, _d) = seat_on("batch-agent", &fake, &["--fact", "seat_default=gpt-fake", "--fact", "batch_chat=true"]);
    let id = send(port, "start an agent for me");
    let _ = ended(port, &id);
    let m = wait("the agent message", || history(port).into_iter().find(|m| m["sent_by"] == "agent" && m["agent"] == "probe agent"));
    assert_eq!(m["sent_by"], "agent", "the script wrote an Agent and set `go`: {m}");
}

#[test]
fn the_batch_prompt_is_the_memory_doctrine_without_the_agents_only_tools() {
    let fake = Fake::start(|n, body| if n == 1 { completion(&batch_reply(body, "batched")) } else { completion("answer") });
    let (_run, port, _d) = seat_on("batch-note", &fake, &["--fact", "seat_default=gpt-fake", "--fact", "batch_chat=true", "--fact", r#"chat_tools=["run_agent","entity_write"]"#]);
    let id = send(port, "hello");
    let _ = ended(port, &id);
    let sys = fake.body(0)["messages"][0]["content"].as_str().unwrap().to_string();
    assert!(sys.contains("an AGENT") && sys.contains("Edit:") && sys.contains("commit and push"), "a script is told it may do the work and start agents: {sys}");
    assert!(!sys.contains("you work through agents"), "the agents-only tool doctrine never reaches a script (no run_agent/entity_* here): {sys}");
    assert!(sys.contains("search the ChatMessage entities"), "the memory doctrine rides along: {sys}");
    assert!(sys.contains("done by RECURSION") && sys.contains("five sub-scripts, not one"), "a multi-step task is done by recursion, in one run: {sys}");
    assert!(sys.contains("You do NOT wait for an agent"), "an agent is detach-only (its answer is not readable here): {sys}");
}

#[test]
fn an_agent_does_not_start_another_agent_the_same_task_cannot_cascade() {
    let outer = "('Agent:' + this.run + '-a') = Agent(title: 'outer agent', prompt: 'do the task', n: this.run, model: this.model, banner: ${this.scr}['ban'])\n('Agent:' + this.run + '-a').go = True";
    let inner = "('Agent:' + this.run + '-b') = Agent(title: 'inner agent', prompt: 'do the task again', n: this.run, model: this.model, banner: ${this.scr}['ban'])\n('Agent:' + this.run + '-b').go = True";
    let fake = Fake::start(move |n, body| match n {
        1 => completion(&batch_reply_run(body, outer, "{'started': 'outer'}")),
        2 => completion("started the outer agent"),
        3 => completion(&format!("```run\n{inner}\n```\n```read\n{{'delegated': 'inner'}}\n```")),
        _ => completion("the agent did what it could"),
    });
    let (_run, port, _d) = seat_on("batch-noagents", &fake, &["--fact", "seat_default=gpt-fake", "--fact", "batch_chat=true"]);
    let id = send(port, "start one agent");
    let _ = ended(port, &id);
    let outer_msg = wait("the outer agent", || history(port).into_iter().find(|m| m["agent"] == "outer agent" && (m["state"] == "done" || m["state"] == "error")));
    assert_eq!(outer_msg["sent_by"], "agent", "{outer_msg}");
    std::thread::sleep(Duration::from_secs(2));
    let inner_msg = history(port).into_iter().find(|m| m["agent"] == "inner agent");
    assert!(inner_msg.is_none(), "an agent does not start another agent: {inner_msg:?}");
}

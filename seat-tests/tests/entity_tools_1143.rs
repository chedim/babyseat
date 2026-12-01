//! The entity tools of the door (#1143, operator 2026-11-29): `entity_create {spec, props}`, `entity_update {spec, props}`, `entity_delete {spec}`, and the watches `add_watch {entity, prop, guard, task}` / `remove_watch {id}`:
//! a fired watch starts an agent (packs/watch.c1f). There is NEVER a real endpoint here: the model endpoint is a tiny HTTP server in this file (`Fake`), on 127.0.0.1.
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
const PACKS: &[&str] = &["boot.c1f", "fs.c1f", "edit.c1f", "proc.c1f", "fetch.c1f", "sql.c1f", "store.c1f", "door.c1f", "door_tools.c1f", "semtext.c1f", "mentions.c1f", "router.c1f", "chat.c1f", "chat_turn.c1f", "chat_oai.c1f", "model_chat.c1f", "llm.c1f", "agent.c1f", "watch.c1f"];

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
fn history(port: u16) -> Vec<J> {
    let (st, body) = http(port, "GET", "/membrane/chat/messages?limit=50", "");
    assert_eq!(st, 200, "{body}");
    let v: J = serde_json::from_str(&body).unwrap();
    v.as_array().cloned().or_else(|| v["messages"].as_array().cloned()).unwrap_or_default()
}
fn read(port: u16, code: &str) -> String { call(port, "run_cliff", json!({"code": code})).0 }

#[test]
fn entity_create_update_and_delete_make_change_and_remove_an_entity_and_say_what_they_did() {
    let fake = Fake::start(|_, _| completion("x"));
    let (_run, port, _d) = seat_on("ent-tools", &fake, &["--fact", "seat_default=gpt-fake"]);
    let (t, e) = call(port, "entity_create", json!({"spec": "Note:n1", "props": {"text": "hi", "n": 3}}));
    assert!(!e && t.contains("created Note:n1") && t.contains("Note:n1"), "{t}");
    assert_eq!(read(port, "${'Note:n1'}['text']"), "hi");
    assert_eq!(read(port, "${'Note:n1'}['n']"), "3");
    let (t, e) = call(port, "entity_create", json!({"spec": "Note:n1", "props": {"text": "again"}}));
    assert!(e && t.contains("already exists"), "creating what exists is refused: {t}");
    assert_eq!(read(port, "${'Note:n1'}['text']"), "hi", "and changes nothing");
    let (t, e) = call(port, "entity_update", json!({"spec": "Note:n1", "props": {"text": "bye", "extra": true}}));
    assert!(!e && t.contains("updated Note:n1"), "{t}");
    assert_eq!(read(port, "${'Note:n1'}['text']"), "bye");
    assert_eq!(read(port, "${'Note:n1'}['n']"), "3", "an update leaves the other properties");
    let (t, e) = call(port, "entity_update", json!({"spec": "Note:nope", "props": {"text": "x"}}));
    assert!(e && t.contains("does not exist"), "{t}");
    let (t, e) = call(port, "entity_update", json!({"spec": "Note:n1", "props": {}}));
    assert!(e && t.contains("needs props"), "{t}");
    let (t, e) = call(port, "entity_create", json!({"spec": "nocolon", "props": {"a": 1}}));
    assert!(e && t.contains("needs spec"), "{t}");
    let (t, e) = call(port, "entity_delete", json!({"spec": "Note:n1"}));
    assert!(!e && t.contains("deleted Note:n1"), "{t}");
    assert!(read(port, "${'Note:n1'}['text']").starts_with("null"), "gone");
    let (t, e) = call(port, "entity_delete", json!({"spec": "Note:n1"}));
    assert!(e && t.contains("does not exist"), "{t}");
}

fn watch_agents(port: u16) -> Vec<J> { history(port).into_iter().filter(|m| m["sent_by"] == "agent" && m["agent"].as_str().map_or(false, |t| t.starts_with("watch "))).collect() }
fn level(port: u16, v: i64) { let (t, e) = call(port, "entity_update", json!({"spec": "Note:w", "props": {"level": v}})); assert!(!e, "{t}"); }

#[test]
fn a_watch_starts_an_agent_when_its_guard_turns_true_once_per_change_and_remove_watch_ends_it() {
    let fake = Fake::start(|_, _| completion("```run\n```\n```read\n{'ok': 1}\n```"));
    let (_run, port, _d) = seat_on("ent-watch", &fake, &["--fact", "seat_default=gpt-fake"]);
    assert!(!call(port, "entity_create", json!({"spec": "Note:w", "props": {"level": 3}})).1);
    let (t, e) = call(port, "add_watch", json!({"entity": "Note:w", "prop": "level", "guard": "this.value > 5", "task": "look at the level"}));
    assert!(!e && t.contains("added"), "{t}");
    let id = t.split_whitespace().nth(1).unwrap().to_string();
    assert_eq!(watch_agents(port).len(), 0, "the guard is false: nothing starts");
    level(port, 9);
    let a = wait("the watch to start an agent", || { let a = watch_agents(port); (a.len() == 1).then_some(a) });
    assert!(a[0]["agent"].as_str().unwrap().contains(&id), "the title names the watch: {}", a[0]["agent"]);
    let prompt = fake.body(0).to_string();
    assert!(prompt.contains("look at the level") && prompt.contains("level") && prompt.contains("9"), "the agent is given the task and what fired it: {prompt}");
    level(port, 10);
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(watch_agents(port).len(), 1, "the guard stays true: no second agent");
    level(port, 1);
    level(port, 9);
    wait("the second agent", || (watch_agents(port).len() == 2).then_some(()));
    let (t, e) = call(port, "remove_watch", json!({"id": id}));
    assert!(!e && t.contains("removed"), "{t}");
    level(port, 1);
    level(port, 9);
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(watch_agents(port).len(), 2, "a removed watch starts nothing");
    let (t, e) = call(port, "remove_watch", json!({"id": id}));
    assert!(e && t.contains("no watch"), "{t}");
    let (t, e) = call(port, "add_watch", json!({"entity": "Note:w", "prop": "level", "guard": "", "task": "x"}));
    assert!(e && t.contains("needs"), "{t}");
}

#[test]
fn add_watch_refuses_a_guard_that_does_not_evaluate_and_keeps_nothing() {
    let fake = Fake::start(|_, _| completion("```run\n```\n```read\n{'ok': 1}\n```"));
    let (_run, port, _d) = seat_on("ent-badguard", &fake, &["--fact", "seat_default=gpt-fake"]);
    assert!(!call(port, "entity_create", json!({"spec": "Note:w", "props": {"level": 3}})).1);
    // a guard that does not parse, and one that parses but cannot be evaluated (it calls what is not a built-in)
    for guard in ["this.value >", "nosuch(this.value) > 5"] {
        let (t, e) = call(port, "add_watch", json!({"entity": "Note:w", "prop": "level", "guard": guard, "task": "never"}));
        assert!(e && t.starts_with("refused") && t.contains("guard") && t.contains("not kept"), "{guard}: {t}");
    }
    // a property with no value cannot be checked against the guard (a call on null never reports what is wrong with it): refused, and the reason says so
    for (entity, prop) in [("Note:missing", "level"), ("Note:w", "nothing")] {
        let (t, e) = call(port, "add_watch", json!({"entity": entity, "prop": prop, "guard": "this.value > 1", "task": "never"}));
        assert!(e && t.contains("no value yet") && t.contains("cannot be checked"), "{entity}.{prop}: {t}");
    }
    let (t, e) = call(port, "list_watches", json!({}));
    assert!(!e && t.contains("no watches"), "a refused watch is not kept: {t}");
}

#[test]
fn a_watch_whose_guard_breaks_later_says_so_loudly_by_starting_an_agent_and_list_watches_shows_it() {
    let fake = Fake::start(|_, _| completion("```run\n```\n```read\n{'ok': 1}\n```"));
    let (_run, port, _d) = seat_on("ent-broke", &fake, &["--fact", "seat_default=gpt-fake"]);
    assert!(!call(port, "entity_create", json!({"spec": "Note:w", "props": {"level": "a"}})).1);
    let (t, e) = call(port, "add_watch", json!({"entity": "Note:w", "prop": "level", "guard": "len(this.value) > 2", "task": "look at the level"}));
    assert!(!e, "{t}");
    let id = t.split_whitespace().nth(1).unwrap().to_string();
    let (t, _) = call(port, "list_watches", json!({}));
    assert!(t.lines().find(|l| l.starts_with(&id)).unwrap().contains("armed"), "{t}");
    // the value becomes a number: the guard (len of it) can no longer be evaluated
    assert!(!call(port, "entity_update", json!({"spec": "Note:w", "props": {"level": 5}})).1);
    let a = wait("the broken watch to start an agent", || { let a = watch_agents(port); (!a.is_empty()).then_some(a) });
    assert!(a[0]["agent"].as_str().unwrap().contains("broken"), "the agent's title says the watch is broken: {}", a[0]["agent"]);
    let prompt = fake.body(0).to_string();
    assert!(prompt.contains(&id) && prompt.contains("cannot be evaluated"), "the agent is told which watch and why: {prompt}");
    let (t, _) = call(port, "list_watches", json!({}));
    assert!(t.lines().find(|l| l.starts_with(&id)).unwrap().contains("broken"), "{t}");
}

#[test]
fn entity_query_says_when_a_page_is_full_and_when_k_was_cut_to_the_cap() {
    let fake = Fake::start(|_, _| completion("x"));
    let (_run, port, _d) = seat_on("ent-page", &fake, &["--fact", "seat_default=gpt-fake"]);
    for i in 0..5 { let (t, e) = call(port, "entity_create", json!({"spec": format!("Pg:{i}"), "props": {"n": i}})); assert!(!e, "{t}"); }
    let (t, e) = call(port, "entity_query", json!({"q": "kind:Pg", "k": 3}));
    assert!(!e && t.contains("a page of 3 rows") && t.contains("offset=3"), "a full page names the next offset: {t}");
    let (t, _) = call(port, "entity_query", json!({"q": "kind:Pg", "k": 50}));
    assert!(!t.contains("a page of"), "a page with room left is not a cut: {t}");
    let (t, _) = call(port, "entity_query", json!({"q": "kind:Pg", "k": 500}));
    assert!(!t.contains("(k is at most 100"), "5 rows under a k of 500 is no cut: {t}");
}

#[test]
fn entity_read_with_props_gives_those_values_says_why_one_is_missing_and_says_when_a_value_was_cut() {
    let fake = Fake::start(|_, _| completion("x"));
    let (_run, port, _d) = seat_on("ent-props", &fake, &["--fact", "seat_default=gpt-fake"]);
    let long = "w".repeat(6000);
    let (t, e) = call(port, "entity_create", json!({"spec": "Note:rd", "props": {"text": "hello there", "n": 3, "long": long}}));
    assert!(!e, "{t}");
    let (t, e) = call(port, "entity_read", json!({"spec": "Note:rd"}));
    assert!(!e && !t.contains("hello there"), "a whole read still prints no values: {t}");
    let (t, e) = call(port, "entity_read", json!({"spec": "Note:rd", "props": ["text", "n", "nope"]}));
    assert!(!e && t.contains("text = hello there") && t.contains("n = 3"), "the named values: {t}");
    assert!(t.contains("nope") && t.contains("null"), "a missing property says so, with its reason: {t}");
    let (t, _) = call(port, "entity_read", json!({"spec": "Note:rd", "props": ["long"]}));
    assert!(t.contains("cut") && t.contains("6000"), "a long value is cut loudly, with its full length: {t}");
    assert!(t.len() < 5500, "and is not sent whole: {}", t.len());
    let (t, e) = call(port, "entity_read", json!({"spec": "Note:nope", "props": ["text"]}));
    assert!(t.contains("no such entity") || e, "{t}");
}

#[test]
fn the_doorbell_rings_for_any_change_of_what_a_message_renders_not_only_for_a_state_change() {
    let fake = Fake::start(|_, _| Reply::Sse(words(&["done"]), 0));
    let (_run, port, _d) = seat_on("bell-view", &fake, &["--fact", "seat_default=gpt-fake"]);
    let id = send(port, "hello");
    let v = ended(port, &id);
    assert_eq!(v["state"], "done", "{v}");
    std::thread::sleep(Duration::from_millis(1500));
    let bell = |p: u16| read(p, "str(${'Doorbell:chat'}['at'])");
    let before = bell(port);
    assert!(before != "null" && !before.starts_with("null"), "the bell has rung: {before}");
    // a change of what the message's turn shows (its status note): not a state change, and not one of the setters that used to ring
    let w = read(port, &format!("membrane::Chat['main:message:{id}']:turn.note = 'working on round 2'"));
    assert!(!w.starts_with("Error"), "{w}");
    let after = wait("the bell to ring for the note", || { let b = bell(port); if b != before { Some(b) } else { None } });
    assert!(after != before, "the bell rang: {before} -> {after}");
    // a tool row appearing in the turn rings it too
    let w = read(port, &format!("membrane::Chat['main:message:{id}']:turn:tool['t1'] = ChatTool(name: 'x')"));
    assert!(!w.starts_with("Error"), "{w}");
    let after2 = wait("the bell to ring for the tool row", || { let b = bell(port); if b != after { Some(b) } else { None } });
    assert!(after2 != after, "the bell rang for the tool row: {after} -> {after2}");
}

#[test]
fn a_round_that_could_not_go_on_ends_the_turn_with_that_failure_and_never_as_a_quiet_empty_answer() {
    // the model is slow: the turn is in round 1 when the round's own setter is refused (what a step budget did to Memo's turn, 2026-11-29: 8 rounds, then `done` with no words)
    let fake = Fake::start(|_n, _b| { std::thread::sleep(Duration::from_millis(4000)); Reply::Sse(words(&["late"]), 0) });
    let (_run, port, _d) = seat_on("round-refused", &fake, &["--fact", "seat_default=gpt-fake"]);
    let id = send(port, "hello");
    let round = format!("membrane::Chat['main:message:{id}']:turn:round['1']");
    wait("round 1 to exist", || { let t = read(port, &format!("str(${{'membrane::Chat:main:message:{id}:turn:round:1'}}['n'])")); if t.starts_with('1') { Some(()) } else { None } });
    let w = read(port, &format!("{round}.refused = 'error in setter oai-next: budget exceeded (100000 steps)'"));
    assert!(!w.starts_with("Error"), "{w}");
    let v = ended(port, &id);
    assert_eq!(v["state"], "error", "the turn ends as a failure: {v}");
    let r = v["response"].as_str().unwrap_or("");
    assert!(r.contains("round 1") && r.contains("budget exceeded"), "and says which round and why: {v}");
}

#[test]
fn entity_read_with_wait_holds_the_reply_while_a_value_is_pending_and_without_it_answers_at_once() {
    let fake = Fake::start(|_, _| completion("x"));
    let (_run, port, _d) = seat_on("ent-hold", &fake, &["--fact", "seat_default=gpt-fake"]);
    // a query that takes about a second: its value is `pending` meanwhile
    let slow = "sql('WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c WHERE x < 4000000) SELECT count(*) AS n FROM c')";
    let (t, e) = call(port, "entity_create", json!({"spec": "Eval:h1", "props": {"read": slow}}));
    assert!(!e, "{t}");
    let (t, _) = call(port, "entity_read", json!({"spec": "Eval:h1", "props": ["val"]}));
    assert!(t.contains("pending"), "with no wait the reply is at once, and says the value is pending: {t}");
    let t0 = Instant::now();
    let (t, e) = call(port, "entity_read", json!({"spec": "Eval:h1", "props": ["val"], "wait": 30}));
    assert!(!e && t.contains("4000000") && !t.contains("pending"), "with a wait the reply is held until the value is there: {t}");
    assert!(t0.elapsed() < Duration::from_secs(25), "and not for the whole wait: {:?}", t0.elapsed());
}

#[test]
fn entity_query_takes_a_match_pattern_and_answers_its_rows_as_run_cliff_would() {
    let fake = Fake::start(|_, _| completion("x"));
    let (_run, port, _d) = seat_on("ent-match", &fake, &["--fact", "seat_default=gpt-fake"]);
    for (k, n, st, after) in [("a", 3, "open", json!(["Job:b"])), ("b", 2, "done", json!([])), ("c", 1, "open", json!(["Job:b"]))] {
        let (t, e) = call(port, "entity_create", json!({"spec": format!("Job:{k}"), "props": {"name": format!("job {k}"), "n": n, "state": st, "after": after}}));
        assert!(!e, "{t}");
    }
    let (t, e) = call(port, "entity_query", json!({"q": "match (j:Job) where j.state == 'open' return j.name order by j.n"}));
    assert!(!e, "{t}");
    assert_eq!(serde_json::from_str::<J>(t.lines().next().unwrap()).unwrap(), json!(["job c", "job a"]), "the rows of the match, as a list: {t}");
    let (t, e) = call(port, "entity_query", json!({"q": "MATCH (a:Job)-[:after]->(b:Job) RETURN a.name, b.name AS then ORDER BY a.n"}));
    assert!(!e, "{t}");
    assert_eq!(serde_json::from_str::<J>(t.lines().next().unwrap()).unwrap(), json!([{"a.name": "job c", "then": "job b"}, {"a.name": "job a", "then": "job b"}]), "{t}");
    let (t, e) = call(port, "entity_query", json!({"q": "match (a)-[:after]->(b) return a"}));
    assert!(e || t.contains("class"), "a pattern that cannot be read says why, in the result: {t}");
    let (t, e) = call(port, "entity_query", json!({"q": "match (j:Job) return j.state, count(j) as n, collect(j.name) as names order by n desc"}));
    assert!(!e, "{t}");
    assert_eq!(serde_json::from_str::<J>(t.lines().next().unwrap()).unwrap(), json!([{"j.state": "open", "n": 2, "names": ["job a", "job c"]}, {"j.state": "done", "n": 1, "names": ["job b"]}]), "{t}");
    let (t, e) = call(port, "entity_query", json!({"q": "optional match (j:Job) return j"}));
    assert!(e && t.contains("optional match"), "optional match is named as a clause that is not built, not as an unsupported kind term: {t}");
    let (t, e) = call(port, "entity_query", json!({"q": "kind:Job"}));
    assert!(!e && t.contains("Job:a"), "the kind query is as it was: {t}");
}

#[test]
fn a_channel_is_opened_driven_and_closed_through_entity_write_and_each_reply_carries_its_receipt() {
    let fake = Fake::start(|_, _| completion("x"));
    let (_run, port, _d) = seat_on("ent-channel", &fake, &["--fact", "seat_default=gpt-fake"]);
    let w = |prop: &str, v: J| call(port, "entity_write", json!({"spec": "Channel:door", "prop": prop, "value": v, "wait": 15}));
    let (t, e) = w("open", json!({"id": "o1", "cmd": "sh"}));
    assert!(!e && t.contains("receipt:") && t.contains("\"status\":\"ok\""), "open answers with its receipt: {t}");
    w("send", json!({"id": "s1", "text": "cd /usr && export DOOR_PROBE=kept"}));
    let (t, e) = w("send", json!({"id": "s2", "text": "pwd; echo $DOOR_PROBE"}));
    assert!(!e && t.contains("/usr") && t.contains("kept"), "the program kept its directory and its variable between two writes: {t}");
    let (t, _) = w("close", json!({"id": "c1"}));
    assert!(t.contains("\"status\":\"ok\""), "{t}");
    let (t, _) = w("send", json!({"id": "s3", "text": "echo nope"}));
    assert!(t.contains("open"), "a send after close says to open it: {t}");
}

#[test]
fn entity_query_finds_stored_entities_by_their_text_with_a_snippet_in_one_call() {
    let fake = Fake::start(|_, _| completion("x"));
    let (_run, port, _d) = seat_on("ent-text", &fake, &["--fact", "seat_default=gpt-fake"]);
    for (k, t) in [("a", "The Harbour Light was seen from the quay at dusk"), ("b", "a note about the market and the bread"), ("c", "the harbour light again, now from the pier")] {
        let (r, e) = call(port, "entity_create", json!({"spec": format!("Doc:{k}"), "props": {"text": t}}));
        assert!(!e, "{r}");
    }
    let (t, e) = call(port, "entity_query", json!({"q": "kind:Doc & text~:harbour light"}));
    assert!(!e, "{t}");
    assert!(t.contains("Doc:a") && t.contains("Doc:c") && !t.contains("Doc:b"), "only the texts that hold it, whatever their case: {t}");
    assert!(t.contains("Harbour Light was seen"), "each row carries a snippet around the hit: {t}");
    let (t, _) = call(port, "entity_query", json!({"q": "kind:Doc & text~:harbour light", "count": true}));
    assert!(t.starts_with("2 entity(ies)"), "the count counts the texts that hold it: {t}");
    let (t, _) = call(port, "entity_query", json!({"q": "text~:bread"}));
    assert!(t.contains("Doc:b"), "a text term alone searches every stored entity: {t}");
    let (t, e) = call(port, "entity_query", json!({"q": "kind:Doc & text~:nothing like this anywhere"}));
    assert!(!e && t.starts_with("0 entity(ies)"), "no hit says so: {t}");
    let (t, _) = call(port, "entity_query", json!({"q": "bogus:1 & text~:bread"}));
    assert!(t.contains("unsupported term bogus:1"), "the other terms are still checked: {t}");
}

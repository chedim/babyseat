//! The OpenAI-compatible chat rung (#1143, step 1b of the release swap): a chat turn answered by a model that is NOT a claude rung (a `cloud_models`
//! entry with another `backend`), through packs/chat_oai.c1f: one streamed call to `<base_url>/v1/chat/completions`, the door's field tools offered as
//! function tools, each tool call run through the SAME `/mcp tools/call`, the results sent back, until a text answer or `chat_max_turns`.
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
const PACKS: &[&str] = &["boot.c1f", "fs.c1f", "proc.c1f", "fetch.c1f", "sql.c1f", "store.c1f", "door.c1f", "door_tools.c1f", "semtext.c1f", "mentions.c1f", "router.c1f", "chat.c1f", "chat_turn.c1f", "chat_oai.c1f", "model_chat.c1f"];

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
fn seat(tag: &str, base_url: &str, key_env: Option<(&str, &str)>, extra: &[&str]) -> (Run, u16, std::path::PathBuf) { seat_entry(tag, base_url, key_env, extra, None) }
/// the same, with keys added to the model's `cloud_models` entry (`patch`, an object)
fn seat_entry(tag: &str, base_url: &str, key_env: Option<(&str, &str)>, extra: &[&str], patch: Option<J>) -> (Run, u16, std::path::PathBuf) {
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
    let entry = match patch { Some(p) => { let mut e = entry; for (k, v) in p.as_object().unwrap() { e[0][k] = v.clone(); } e } None => entry };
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

#[test]
fn a_plain_answer_turn_is_one_streamed_call_with_the_doctrine_the_message_and_the_field_tools() {
    let fake = Fake::start(|_, _| {
        let mut ev = words(&["Hel", "lo ", "there"]);
        ev.push(json!({"choices": [], "usage": {"prompt_tokens": 11, "completion_tokens": 3, "total_tokens": 14}}));
        Reply::Sse(ev, 0)
    });
    let (mut run, port, _dir) = seat_on("oai-plain", &fake, &[]);
    let id = send(port, "say hello");
    let v = ended(port, &id);
    assert_eq!(v["state"], "done", "{v}");
    assert_eq!(v["response"], "Hello there");
    assert_eq!(v["tools"], json!([]));
    assert_eq!(fake.calls(), 1, "one call: no tool, no second round");
    let (seen_path, seen_head) = { let g = fake.seen.lock().unwrap(); (g[0].path.clone(), g[0].head.clone()) };
    assert_eq!(seen_path, "/v1/chat/completions");
    assert!(seen_head.contains(&format!("authorization: bearer {}", KEY.to_lowercase())), "the key rides as a bearer: {seen_head}");
    let b = fake.body(0);
    assert_eq!(b["model"], "gpt-fake");
    assert_eq!(b["stream"], json!(true));
    let m = b["messages"].as_array().unwrap();
    assert_eq!(m.len(), 2, "the system prompt and the message, no history: {b}");
    assert_eq!(m[0]["role"], "system");
    let sys = m[0]["content"].as_str().unwrap();
    assert!(sys.contains("Modify your banner to help you maintain continuity.") && sys.contains("CONVERSATION: main"), "the doctrine and the banner, as the claude turn gets them: {sys}");
    assert_eq!(m[1], json!({"role": "user", "content": "say hello"}));
    let names: Vec<&str> = b["tools"].as_array().unwrap().iter().map(|t| t["function"]["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["run_cliff"], "a model turn is offered run_cliff alone by default");
    // the schemas are the door's own
    let (_, tl) = http(port, "POST", "/mcp", &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}}).to_string());
    let tl: J = serde_json::from_str(&tl).unwrap();
    for (i, t) in tl["result"]["tools"].as_array().unwrap().iter().filter(|t| t["name"] == "run_cliff").enumerate() {
        assert_eq!(b["tools"][i], json!({"type": "function", "function": {"name": t["name"], "description": t["description"], "parameters": t["inputSchema"]}}));
    }
    assert_eq!(v["turn"]["usage"], json!({"input_tokens": 11, "output_tokens": 3}), "the endpoint's own numbers: {v}");
    assert!(terminate(&mut run));
}

#[test]
fn the_reasoning_tokens_an_endpoint_reports_are_kept_on_the_turn_summed_over_its_rounds_and_absent_when_it_says_none() {
    // the endpoint says how much of the completion was hidden reasoning (`completion_tokens_details.reasoning_tokens`): the turn keeps it beside the input and the output, so the output can be told apart
    let fake = Fake::start(|_, _| {
        let mut ev = words(&["ok"]);
        ev.push(json!({"choices": [], "usage": {"prompt_tokens": 11, "completion_tokens": 30, "completion_tokens_details": {"reasoning_tokens": 22}}}));
        Reply::Sse(ev, 0)
    });
    let (mut run, port, _dir) = seat_on("oai-reasoning", &fake, &[]);
    let id = send(port, "think about it");
    let v = ended(port, &id);
    assert_eq!(v["state"], "done", "{v}");
    assert_eq!(v["turn"]["usage"], json!({"input_tokens": 11, "output_tokens": 30, "reasoning_tokens": 22}), "{v}");
    assert!(terminate(&mut run));
}

#[test]
fn a_models_reasoning_setting_rides_in_the_request_and_is_absent_when_the_entry_has_none() {
    let fake = Fake::start(|_, _| { let mut ev = words(&["ok"]); ev.push(json!({"choices": [], "usage": {"prompt_tokens": 1, "completion_tokens": 1}})); Reply::Sse(ev, 0) });
    let (mut run, port, _d) = seat_entry("oai-effort", &format!("http://127.0.0.1:{}", fake.port), Some(("FAKE_OAI_KEY", KEY)), &[], Some(json!({"reasoning": {"effort": "low"}})));
    let id = send(port, "hi");
    assert_eq!(ended(port, &id)["state"], "done");
    assert_eq!(fake.body(0)["reasoning"], json!({"effort": "low"}), "the entry's reasoning setting is the request's: {}", fake.body(0));
    assert!(terminate(&mut run));
    let fake2 = Fake::start(|_, _| { let mut ev = words(&["ok"]); ev.push(json!({"choices": [], "usage": {"prompt_tokens": 1, "completion_tokens": 1}})); Reply::Sse(ev, 0) });
    let (mut run2, port2, _d2) = seat_on("oai-noeffort", &fake2, &[]);
    let id2 = send(port2, "hi");
    assert_eq!(ended(port2, &id2)["state"], "done");
    assert!(fake2.body(0).get("reasoning").is_none(), "no setting, no field: {}", fake2.body(0));
    assert!(terminate(&mut run2));
}

#[test]
fn the_cached_tokens_an_endpoint_reports_are_kept_on_the_turn_beside_the_reasoning_ones() {
    let fake = Fake::start(|_, _| {
        let mut ev = words(&["ok"]);
        ev.push(json!({"choices": [], "usage": {"prompt_tokens": 100, "completion_tokens": 30, "completion_tokens_details": {"reasoning_tokens": 22}, "prompt_tokens_details": {"cached_tokens": 80}}}));
        Reply::Sse(ev, 0)
    });
    let (mut run, port, _d) = seat_on("oai-cached", &fake, &[]);
    let id = send(port, "hi");
    let v = ended(port, &id);
    assert_eq!(v["turn"]["usage"], json!({"input_tokens": 100, "output_tokens": 30, "reasoning_tokens": 22, "cached_tokens": 80}), "{v}");
    assert!(terminate(&mut run));
}

#[test]
fn a_tool_call_runs_through_the_doors_own_tool_logic_and_its_result_goes_back_to_the_model() {
    let fake = Fake::start(|n, _| if n == 1 {
        Reply::Sse(tool_round("call_a1", "entity_write", r#"{"spec":"Thing:probe","prop":"x","value":5}"#), 0)
    } else { Reply::Sse(words(&["It is ", "written."]), 0) });
    let (mut run, port, _dir) = seat_on("oai-tool", &fake, &["--fact", FULL]);
    let id = send(port, "write it");
    let v = ended(port, &id);
    assert_eq!(v["state"], "done", "{v}");
    assert_eq!(v["response"], "It is written.");
    assert_eq!(v["tools"], json!(["entity_write"]));
    assert_eq!(fake.calls(), 2);
    let (t, e) = call(port, "run_cliff", json!({"code": "${'Thing:probe'}['x']"}));
    assert!(!e && t == "5", "the write reached the field: {t}");
    // round two: the conversation so far, the assistant's call, the door's own text as the tool result
    let m = fake.body(1)["messages"].clone();
    let m = m.as_array().unwrap();
    assert_eq!(m.len(), 4, "{m:?}");
    assert_eq!(m[1]["content"], "write it");
    assert_eq!(m[2]["role"], "assistant");
    assert_eq!(m[2]["tool_calls"][0], json!({"id": "call_a1", "type": "function", "function": {"name": "entity_write", "arguments": r#"{"spec":"Thing:probe","prop":"x","value":5}"#}}));
    assert_eq!(m[3]["role"], "tool");
    assert_eq!(m[3]["tool_call_id"], "call_a1");
    assert!(m[3]["content"].as_str().unwrap().starts_with("wrote Thing:probe.x"), "the same reply text as /mcp tools/call gives: {m:?}");
    let told = m[3]["content"].as_str().unwrap().to_string();
    // the tool is an entity under the turn, like the claude turn's
    let (n, _) = call(port, "run_cliff", json!({"code": format!("${{'{}'}}['{}']", format!("membrane::Chat:main:message:{id}:turn:tool:call_a1"), "name")}));
    assert_eq!(n, "entity_write");
    let (r, _) = call(port, "run_cliff", json!({"code": format!("${{'{}'}}['{}']", format!("membrane::Chat:main:message:{id}:turn:tool:call_a1"), "result")}));
    assert_eq!(r, told, "the tool entity holds the very text the model got");
    assert!(terminate(&mut run));
}

#[test]
fn the_answer_is_streamed_into_the_event_stream_as_it_arrives() {
    let fake = Fake::start(|_, _| Reply::Sse(words(&["one ", "two ", "three"]), 250));
    let (mut run, port, _dir) = seat_on("oai-stream", &fake, &[]);
    let id = send(port, "count");
    let (st, body) = http(port, "GET", &format!("/membrane/chat/message/{id}/events"), "");
    assert_eq!(st, 200);
    let evs: Vec<J> = body.lines().filter_map(|l| l.strip_prefix("data:")).filter_map(|d| serde_json::from_str(d.trim()).ok()).collect();
    let partial: Vec<&str> = evs.iter().filter(|e| e["state"] == "running").filter_map(|e| e["response"].as_str()).collect();
    assert!(partial.iter().any(|p| !p.is_empty() && p.len() < "one two three".len() && "one two three".starts_with(p)), "a running event shows a part of the answer: {partial:?}");
    let last = evs.last().unwrap();
    assert_eq!((last["state"].as_str(), last["response"].as_str()), (Some("done"), Some("one two three")), "{last}");
    assert!(terminate(&mut run));
}

/// each ROUND keeps its own numbers (`used`: {in, out, think, cached}), so the turn's reasoning can be told round by round after the reply streams are collected (a turn's `usage` is only the sum)
#[test]
fn each_round_keeps_its_own_token_numbers_on_its_row() {
    let fake = Fake::start(|n, _| {
        let mut ev = if n == 1 { tool_round("call_u1", "entity_write", r#"{"spec":"Thing:probe","prop":"x","value":5}"#) } else { words(&["done"]) };
        let (out, think, cached) = if n == 1 { (40, 30, 5) } else { (12, 2, 60) };
        ev.push(json!({"choices": [], "usage": {"prompt_tokens": 100 * n, "completion_tokens": out, "completion_tokens_details": {"reasoning_tokens": think}, "prompt_tokens_details": {"cached_tokens": cached}}}));
        Reply::Sse(ev, 0)
    });
    let (mut run, port, dir) = seat_on("oai-used", &fake, &["--fact", FULL]);
    let id = send(port, "write it");
    assert_eq!(ended(port, &id)["state"], "done");
    let round = |n: u32| format!("membrane::Chat:main:message:{id}:turn:round:{n}");
    let used = wait("the rounds' numbers stored", || {
        let db = rusqlite::Connection::open_with_flags(dir.join("field.sqlite3"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
        let u = |k: String| -> Option<J> { let b = db.query_row("SELECT body FROM c_field WHERE k = ?1", [k], |r| r.get::<_, String>(0)).ok()?; let j: J = serde_json::from_str(&b).ok()?; j["props"].get("used").filter(|x| !x.is_null()).cloned() };
        Some((u(round(1))?, u(round(2))?))
    });
    assert_eq!(used.0, json!({"in": 100, "out": 40, "think": 30, "cached": 5}), "round 1: {used:?}");
    assert_eq!(used.1, json!({"in": 200, "out": 12, "think": 2, "cached": 60}), "round 2: {used:?}");
    assert!(terminate(&mut run));
}

/// a round is stored without the conversation: round n+1 used to hold a copy of everything before it (messages of rounds 1..n again), so a turn of n rounds stored n(n+1)/2 messages; Memo's
/// 3,970 round rows were 180 MB of that, one of them 6.9 MB. The conversation of a RUNNING turn is derived from the previous round (the request still carries all of it, the test above), and a
/// finished turn's rounds compute nothing (their numbers are in the turn).
#[test]
fn a_round_stores_no_copy_of_the_conversation_and_a_finished_turns_rounds_compute_nothing() {
    let fake = Fake::start(|n, _| if n == 1 {
        Reply::Sse(tool_round("call_a1", "entity_write", r#"{"spec":"Thing:probe","prop":"x","value":5}"#), 0)
    } else { Reply::Sse(words(&["It is ", "written."]), 0) });
    let (mut run, port, dir) = seat_on("oai-rounds", &fake, &["--fact", FULL]);
    let id = send(port, "write it");
    let v = ended(port, &id);
    assert_eq!(v["state"], "done", "{v}");
    let m = fake.body(1)["messages"].as_array().unwrap().clone();
    assert_eq!(m.len(), 4, "round two still sends the whole conversation: {m:?}");
    // the stored rows: no `messages` anywhere on a round
    let round = |n: u32| format!("membrane::Chat:main:message:{id}:turn:round:{n}");
    let stored = wait("the round rows stored", || {
        let db = rusqlite::Connection::open_with_flags(dir.join("field.sqlite3"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
        let body = |k: String| db.query_row("SELECT body FROM c_field WHERE k = ?1", [k], |r| r.get::<_, String>(0)).ok();
        Some((body(round(1))?, body(round(2))?))
    });
    for (n, body) in [(1, &stored.0), (2, &stored.1)] {
        let j: J = serde_json::from_str(body).unwrap();
        assert!(j["props"].get("messages").map_or(true, |x| x.is_null()), "round {n} stores the conversation: {} bytes", body.len());
    }
    assert!(stored.1.len() < 2000, "round 2's row is {} bytes: it carries no copy of what came before", stored.1.len());
    // a finished turn's round computes none of its stream getters
    let (said, _) = call(port, "run_cliff", json!({"code": format!("${{'{}'}}['said']", round(1))}));
    assert!(said == "" || said == "None" || said.starts_with("null"), "a finished turn's round still computes what it said: {said}");
    assert!(terminate(&mut run));
}

/// `Fetch` is a RESIDENT class (every row is loaded at every boot): the model calls of a finished turn (its streams, its tool replies) are retired with it, not kept for ever. Memo's 5,322
/// `Fetch:oai:` rows were 132 MB loaded at each start, one of them 9 MB. What the turn keeps is in its answer, its ChatTool rows, its numbers and the ModelChat log.
#[test]
fn the_fetch_rows_of_a_finished_turn_are_retired_and_the_turn_keeps_its_answer_tools_and_log() {
    let fake = Fake::start(|n, _| if n == 1 {
        Reply::Sse(tool_round("call_a1", "entity_write", r#"{"spec":"Thing:probe","prop":"x","value":5}"#), 0)
    } else { Reply::Sse(words(&["It is ", "written."]), 0) });
    let (mut run, port, dir) = seat_on("oai-sweep", &fake, &["--fact", FULL]);
    let id = send(port, "write it");
    let v = ended(port, &id);
    assert_eq!(v["state"], "done", "{v}");
    let rows = || {
        let db = rusqlite::Connection::open_with_flags(dir.join("field.sqlite3"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        db.query_row("SELECT count(*) FROM c_field WHERE k LIKE ?1", [format!("Fetch:oai:main:message:{id}%")], |r| r.get::<_, i64>(0)).unwrap()
    };
    wait("the finished turn's Fetch rows retired", || (rows() == 0).then_some(()));
    // what the turn keeps
    let v = view(port, &id);
    assert_eq!((v["response"].clone(), v["tools"].clone()), (json!("It is written."), json!(["entity_write"])), "{v}");
    let (t, _) = call(port, "run_cliff", json!({"code": format!("${{'membrane::Chat:main:message:{id}:turn:tool:call_a1'}}['name']")}));
    assert_eq!(t, "entity_write", "the tool row stays");
    assert!(model_chat(port).contains("write it"), "the ModelChat log stays");
    assert!(terminate(&mut run));
}

#[test]
fn a_tool_error_is_the_tool_result_the_model_gets_and_a_call_that_is_not_json_is_told_so() {
    let fake = Fake::start(|n, _| if n == 1 {
        let mut ev = tool_round("c1", "entity_read", "{}");
        ev.insert(4, delta(json!({"tool_calls": [{"index": 1, "id": "c2", "type": "function", "function": {"name": "entity_read", "arguments": "{oops"}}]}), J::Null));
        Reply::Sse(ev, 0)
    } else { Reply::Sse(words(&["seen"]), 0) });
    let (mut run, port, _dir) = seat_on("oai-toolerr", &fake, &["--fact", FULL]);
    let id = send(port, "break it");
    let v = ended(port, &id);
    assert_eq!(v["state"], "done", "{v}");
    assert_eq!(v["response"], "seen");
    let (door_text, door_err) = call(port, "entity_read", json!({}));
    assert!(door_err);
    let m = fake.body(1)["messages"].clone();
    let m = m.as_array().unwrap();
    assert_eq!(m.len(), 5, "{m:?}");
    assert_eq!((m[3]["role"].as_str(), m[3]["tool_call_id"].as_str(), m[3]["content"].as_str()), (Some("tool"), Some("c1"), Some(door_text.as_str())), "the door's error text, to the model: {m:?}");
    assert_eq!((m[4]["role"].as_str(), m[4]["tool_call_id"].as_str()), (Some("tool"), Some("c2")));
    assert!(m[4]["content"].as_str().unwrap().starts_with("Error: ") && m[4]["content"].as_str().unwrap().contains("not a JSON object"), "{m:?}");
    assert!(terminate(&mut run));
}

#[test]
fn an_endpoint_that_is_down_or_refuses_is_a_failed_turn_whose_cause_is_stored() {
    // nobody listens: the connection is refused
    let (mut run, port, _dir) = seat("oai-down", "http://127.0.0.1:1", Some(("FAKE_OAI_KEY", KEY)), &[]);
    let id = send(port, "anyone there");
    let v = ended(port, &id);
    assert_eq!(v["state"], "error", "{v}");
    let cause = v["response"].as_str().unwrap();
    assert!(cause.contains("gpt-fake") && cause.contains("connect") && cause.contains("127.0.0.1:1"), "the cause names the model and what failed: {cause}");
    let (e, _) = call(port, "run_cliff", json!({"code": format!("${{'{}'}}['{}']", format!("membrane::Chat:main:message:{id}:turn"), "error")}));
    assert_eq!(e, cause, "the turn stores the cause");
    let (r, _) = call(port, "run_cliff", json!({"code": format!("${{'{}'}}['{}']", format!("membrane::Chat:main:message:{id}:turn:response"), "error")}));
    assert_eq!(r, "True");
    assert!(terminate(&mut run));
    // the endpoint answers 500
    let fake = Fake::start(|_, _| Reply::Status(500, r#"{"error":{"message":"the model is overloaded"}}"#.into()));
    let (mut run, port, _dir) = seat_on("oai-500", &fake, &[]);
    let id = send(port, "hello");
    let v = ended(port, &id);
    assert_eq!(v["state"], "error", "{v}");
    let cause = v["response"].as_str().unwrap();
    assert!(cause.contains("500") && cause.contains("the model is overloaded"), "{cause}");
    assert!(terminate(&mut run));
}

#[test]
fn a_missing_key_variable_or_base_url_is_a_failed_turn_that_says_what_to_set() {
    let fake = Fake::start(|_, _| Reply::Sse(words(&["x"]), 0));
    // the variable the entry names is not in the seat's environment
    let (mut run, port, _dir) = seat("oai-nokey", &format!("http://127.0.0.1:{}", fake.port), Some(("FAKE_OAI_KEY", "")), &[]);
    let id = send(port, "hello");
    let v = ended(port, &id);
    assert_eq!(v["state"], "error", "{v}");
    assert!(v["response"].as_str().unwrap().contains("FAKE_OAI_KEY"), "{v}");
    assert_eq!(fake.calls(), 0, "nothing was sent without the key");
    assert!(terminate(&mut run));
    // the entry names no base_url
    let (mut run, port, _dir) = seat("oai-nourl", "", Some(("FAKE_OAI_KEY", KEY)), &[]);
    let id = send(port, "hello");
    let v = ended(port, &id);
    assert_eq!(v["state"], "error", "{v}");
    assert!(v["response"].as_str().unwrap().contains("base_url"), "{v}");
    assert!(terminate(&mut run));
}

/// every file the seat left in its folder: nothing in it may hold `needle`
fn assert_nowhere_on_disk(dir: &std::path::Path, needle: &str) {
    fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) { for e in std::fs::read_dir(d).unwrap().flatten() { let p = e.path(); if p.is_dir() { walk(&p, out) } else { out.push(p) } } }
    let mut files = vec![];
    walk(dir, &mut files);
    let mut seen_store = false;
    for f in files {
        if f.file_name().unwrap().to_string_lossy().starts_with("field.sqlite3") { seen_store = true; }
        let bytes = std::fs::read(&f).unwrap_or_default();
        assert!(!bytes.windows(needle.len()).any(|w| w == needle.as_bytes()), "the key is in {}", f.display());
    }
    assert!(seen_store, "the store was looked at");
}

#[test]
fn the_key_comes_from_the_environment_and_is_in_no_row_journal_log_route_or_answer_even_when_the_endpoint_echoes_it() {
    // the endpoint echoes the key in a 401 page on the second message (a debug line, an auth error)
    let fake = Fake::start(|n, _| if n == 1 { Reply::Sse(words(&["fine"]), 0) } else { Reply::Status(401, format!(r#"{{"error":"invalid api key: {KEY}"}}"#)) });
    let (mut run, port, dir) = seat_on("oai-key", &fake, &[]);
    let id = send(port, "first");
    let v = ended(port, &id);
    assert_eq!(v["state"], "done", "{v}");
    let id2 = send(port, "second");
    let v2 = ended(port, &id2);
    assert_eq!(v2["state"], "error", "{v2}");
    assert!(v2["response"].as_str().unwrap().contains("401") && v2["response"].as_str().unwrap().contains("***"), "the endpoint's words stay, the key is masked: {v2}");
    let seen_head = fake.seen.lock().unwrap()[0].head.clone();
    assert!(seen_head.contains(&KEY.to_lowercase()), "the endpoint did get the key");
    for p in [format!("/membrane/chat/message/{id}"), format!("/membrane/chat/message/{id2}"), "/membrane/chat".to_string(), "/membrane/options".to_string(), "/v1/models".to_string(), "/session".to_string(), "/membrane/chat/messages".to_string()] {
        let (_, b) = http(port, "GET", &p, "");
        assert!(!b.contains(KEY), "the key is in the reply of {p}: {b}");
    }
    // the rows of the store are scanned on disk below (`assert_nowhere_on_disk`): a query lists ids and classes only (#1143)
    for spec in [format!("membrane::Chat:main:message:{id2}:turn"), "Boot:seat".to_string(), format!("Fetch:oai:{id}:1")] {
        let (t, _) = call(port, "entity_read", json!({"spec": spec}));
        assert!(!t.contains(KEY), "the key is in {spec}: {t}");
    }
    assert!(terminate(&mut run));
    assert_nowhere_on_disk(&dir, KEY);
}

#[test]
fn the_loop_stops_at_chat_max_turns_with_a_visible_cause() {
    let fake = Fake::start(|_, _| Reply::Sse(tool_round("again", "entity_query", r#"{"q":"kind:Boot","count":true}"#), 0));
    let (mut run, port, _dir) = seat_on("oai-max", &fake, &["--fact", "chat_max_turns=2"]);
    let id = send(port, "go on forever");
    let v = ended(port, &id);
    assert_eq!(v["state"], "done", "{v}");
    assert!(v["response"].as_str().unwrap().contains("(stopped at the ceiling of 2 turns)"), "{v}");
    assert_eq!(fake.calls(), 2, "the model was called twice and no more");
    assert!(terminate(&mut run));
}

#[test]
fn an_aborted_message_stops_the_loop_at_the_next_round_and_the_model_is_called_no_more() {
    // the page's Stop marks the message `aborted`; the claude CLI is killed, membrama is told, and this rung used to ignore it and call the model until `chat_max_turns` (2048 by default)
    let fake = Fake::start(|_, _| Reply::Sse(tool_round("again", "entity_query", r#"{"q":"kind:Boot","count":true}"#), 150));
    let (mut run, port, _dir) = seat_on("oai-abort", &fake, &["--fact", "chat_max_turns=200"]);
    let id = send(port, "go on forever");
    wait("a second call", || (fake.calls() >= 2).then_some(()));
    assert_eq!(http(port, "POST", &format!("/membrane/chat/message/{id}/abort"), "{}").0, 200);
    let v = wait("the turn to stop", || { let v = view(port, &id); if v["state"] != "running" && v["state"] != "queued" { Some(v) } else { None } });
    assert!(v["response"].as_str().unwrap_or("").contains("stopped"), "the answer says it was stopped: {v}");
    let n = fake.calls();
    assert!(n < 20, "stopped within a few rounds, not at the ceiling: {n} calls");
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(fake.calls(), n, "the model is called no more after the stop");
    assert!(terminate(&mut run));
}

#[test]
fn the_packs_this_rung_runs_on_are_all_in_the_shipped_pack_list() {
    // the release ships exactly the packs apps/barest.packs lists (scripts/dist/build.sh): a pack the openai-compatible turn needs that is not listed is a rung the release does not have
    let list = std::fs::read_to_string(format!("{}/../membrane/apps/barest.packs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let shipped: Vec<&str> = list.lines().map(|l| l.trim()).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    for n in PACKS { let stem = n.trim_end_matches(".c1f"); assert!(shipped.contains(&stem), "{stem} is not in apps/barest.packs, so the release has no openai-compatible rung"); }
}

// ---- the raw exchange of every turn is in ONE entity per chat, `ModelChat:<chat>` (packs/model_chat.c1f) -----------------------------------------------

fn model_chat(port: u16) -> String { call(port, "run_cliff", json!({"code": "${'ModelChat:main'}['text']"})).0 }

#[test]
fn the_raw_exchange_of_a_turn_is_in_the_model_chat_entity_prompt_reply_with_its_thinking_call_and_result_in_order() {
    let fake = Fake::start(|n, _| if n == 1 {
        let mut ev = vec![delta(json!({"content": "<think>need to write</think>writing"}), J::Null)];
        ev.extend(tool_round("call_m1", "entity_write", r#"{"spec":"Thing:probe","prop":"x","value":5}"#));
        Reply::Sse(ev, 0)
    } else { Reply::Sse(words(&["It is ", "written."]), 0) });
    let (mut run, port, _dir) = seat_on("oai-mchat", &fake, &["--fact", FULL]);
    let id = send(port, "write it please");
    assert_eq!(ended(port, &id)["state"], "done");
    let t = wait("the model chat", || { let t = model_chat(port); t.contains("It is written.").then_some(t) });
    let at = |s: &str| t.find(s).unwrap_or_else(|| panic!("{s:?} is not in the model chat:\n{t}"));
    assert!(at("[system]") < at("[user]\nwrite it please") && at("[user]\nwrite it please") < at("<think>need to write</think>writing"), "{t}");
    assert!(at("<think>need to write</think>writing") < at("[call] entity_write") && at("[call] entity_write") < at("[tool]\nwrote Thing:probe.x") && at("[tool]\nwrote Thing:probe.x") < at("[assistant]\nIt is written."), "{t}");
    assert!(t.contains(r#"{"spec":"Thing:probe","prop":"x","value":5}"#), "the call's whole arguments: {t}");
    assert!(!t.contains(KEY), "the key is in no text");
    assert!(terminate(&mut run));
}

#[test]
fn a_second_turn_adds_to_the_model_chat_and_a_failed_turn_says_why_in_it() {
    let fake = Fake::start(|n, _| match n { 1 => Reply::Sse(words(&["first answer"]), 0), _ => Reply::Status(500, "the endpoint is broken".into()) });
    let (mut run, port, _dir) = seat_on("oai-mchat2", &fake, &[]);
    let a = send(port, "one");
    assert_eq!(ended(port, &a)["state"], "done");
    let b = send(port, "two");
    assert_eq!(ended(port, &b)["state"], "error");
    let t = wait("the failure in the model chat", || { let t = model_chat(port); t.contains("the endpoint is broken").then_some(t) });
    assert!(t.find("first answer").unwrap() < t.find("[user]\ntwo").unwrap() && t.find("[user]\ntwo").unwrap() < t.find("the endpoint is broken").unwrap(), "{t}");
    assert!(t.contains("[error]"), "{t}");
    assert!(terminate(&mut run));
}

#[test]
fn the_model_chat_is_bounded_by_the_links_value_size_and_the_oldest_text_goes_first() {
    let fake = Fake::start(|n, _| Reply::Sse(words(&[&format!("answer-{n}-{}", "z".repeat(300))]), 0));
    let (mut run, port, _dir) = seat_on("oai-mchat3", &fake, &["--fact", "link_max_value=2000"]);
    for k in 1..=6 { let id = send(port, &format!("q{k}")); assert_eq!(ended(port, &id)["state"], "done"); }
    let t = wait("the last answer in the model chat", || { let t = model_chat(port); t.contains("answer-6-").then_some(t) });
    assert!(serde_json::to_string(&t).unwrap().chars().count() <= 2000, "{} chars", t.chars().count());
    assert!(t.starts_with("[\u{2026}earlier text dropped]\n"), "{}", &t[..60.min(t.len())]);
    assert!(!t.contains("answer-1-"), "the oldest went first");
    assert!(terminate(&mut run));
}

#[test]
fn every_entry_of_the_model_chat_has_its_time_and_the_seconds_since_the_entry_before_it() {
    // a turn whose first round pauses between its events: the entry of the next round says how long it was since the one before
    let fake = Fake::start(|n, _| if n == 1 {
        let mut ev = vec![delta(json!({"content": "looking"}), J::Null)];
        ev.extend(tool_round("call_t1", "entity_write", r#"{"spec":"Thing:probe","prop":"x","value":5}"#));
        Reply::Sse(ev, 700)
    } else { Reply::Sse(words(&["done."]), 0) });
    let (mut run, port, _dir) = seat_on("oai-mctime", &fake, &["--fact", FULL]);
    let id = send(port, "write it");
    assert_eq!(ended(port, &id)["state"], "done");
    let t = wait("the model chat", || { let t = model_chat(port); t.contains("done.").then_some(t) });
    let stamps: Vec<&str> = t.lines().filter(|l| l.starts_with("[at ")).collect();
    assert!(stamps.len() >= 2, "each entry has a stamp line: {t}");
    let shape = |l: &str| { let b = l.as_bytes(); l.ends_with(']') && b.len() >= 10 && b[5].is_ascii_digit() && b[6] == b':' && b[8].is_ascii_digit() };
    assert!(shape(stamps[0]), "the first stamp is `[at HH:MM]`: {:?}", stamps[0]);
    assert!(stamps[1..].iter().all(|l| l.contains("s after the entry before]")), "a later stamp says the seconds since the one before: {stamps:?}");
    assert!(terminate(&mut run));
}

#[test]
fn a_seat_that_offers_one_tool_shows_only_it_to_the_model_and_refuses_the_others_while_the_page_keeps_all() {
    // `chat_tools` is a launch fact: the tools a MODEL's turn is offered and may call (its calls carry the turn's header). The door's own list, for the page and a person, is unchanged.
    let fake = Fake::start(|n, _| if n == 1 {
        Reply::Sse(tool_round("call_b1", "entity_write", r#"{"spec":"Thing:barred","prop":"x","value":5}"#), 0)
    } else { Reply::Sse(words(&["Understood."]), 0) });
    let (mut run, port, _dir) = seat_on("oai-one-tool", &fake, &["--fact", r#"chat_tools=["run_cliff"]"#]);
    let id = send(port, "write it");
    let v = ended(port, &id);
    assert_eq!(v["state"], "done", "{v}");
    let names: Vec<String> = fake.body(0)["tools"].as_array().unwrap().iter().map(|t| t["function"]["name"].as_str().unwrap().to_string()).collect();
    assert_eq!(names, ["run_cliff"], "the model is offered the one tool");
    let m = fake.body(1)["messages"].clone();
    let told = m[3]["content"].as_str().unwrap().to_string();
    assert!(told.starts_with("refused") && told.contains("run_cliff"), "a call outside the list is refused and names the tool the seat has: {told}");
    let (t, _) = call(port, "run_cliff", json!({"code": "${'Thing:barred'}['x']"}));
    assert!(t != "5", "nothing was written: {t}");
    let (_, tl) = http(port, "POST", "/mcp", &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}}).to_string());
    let tl: J = serde_json::from_str(&tl).unwrap();
    let all: Vec<&str> = tl["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(all, ["entity_query", "entity_read", "entity_write", "run_cliff", "run_agent", "list_agents", "kill_agent", "entity_create", "entity_update", "entity_delete", "add_watch", "remove_watch", "list_watches"], "the page and a person see the door's whole list");
    assert!(terminate(&mut run));
}

#[test]
fn a_running_turn_says_what_it_is_doing_in_its_turn_note_for_the_page() {
    // round 1 asks for a tool (the model is held for a moment), round 2 answers (held too): the note names the step each time
    let fake = Fake::start(|n, _| {
        std::thread::sleep(Duration::from_millis(1800));
        if n == 1 { Reply::Sse(tool_round("c1", "entity_query", r#"{"q": "kind:Boot"}"#), 0) } else { Reply::Sse(words(&["done"]), 0) }
    });
    let (_run, port, _d) = seat_on("oai-note", &fake, &[r#"--fact"#, r#"chat_tools=["entity_query","run_cliff"]"#]);
    let id = send(port, "look");
    let note = |port: u16| -> String { let (_, b) = http(port, "GET", &format!("/membrane/chat/message/{id}"), ""); let v: J = serde_json::from_str(&b).unwrap(); v["turn"]["note"].as_str().unwrap_or("").to_string() };
    let first = wait("the note of round 1", || { let n = note(port); n.contains("round 1").then_some(n) });
    assert!(first.contains("asking the model"), "{first}");
    let second = wait("the note of round 2", || { let n = note(port); n.contains("round 2").then_some(n) });
    assert!(second.contains("asking the model"), "{second}");
    let v = ended(port, &id);
    assert_eq!(v["response"], "done");
}

#[test]
fn a_long_tool_result_is_trimmed_in_the_loop_but_kept_whole_on_the_tool_row() {
    let fake = Fake::start(|n, _| if n == 1 {
        Reply::Sse(tool_round("call_a1", "entity_read", r#"{"spec":"Big:x","props":["t"]}"#), 0)
    } else { Reply::Sse(words(&["done"]), 0) });
    let (mut run, port, _dir) = seat_on("oai-trim-cap", &fake, &["--fact", "oai_tool_cap=40", "--fact", r#"chat_tools=["entity_read"]"#]);
    let (w, e) = call(port, "entity_write", json!({"spec": "Big:x", "prop": "t", "value": "z".repeat(300)}));
    assert!(!e, "the entity is written: {w}");
    let id = send(port, "read it");
    let v = ended(port, &id);
    assert_eq!(v["state"], "done", "{v}");
    let m = fake.body(1)["messages"].as_array().unwrap().clone();
    let last = m.last().unwrap();
    assert_eq!(last["role"], "tool");
    let content = last["content"].as_str().unwrap();
    assert!(content.contains("trimmed"), "the tool result in the loop is trimmed: {content}");
    assert!(content.len() < 200, "the trimmed result is small: {}", content.len());
    let (full, _) = call(port, "entity_read", json!({"spec": format!("membrane::Chat:main:message:{id}:turn:tool:call_a1"), "prop": "result"}));
    assert!(full.len() > 40 && !full.contains("trimmed"), "the tool row keeps the whole result: {full}");
    assert!(terminate(&mut run));
}

#[test]
fn the_loop_keeps_only_the_last_rounds_of_a_long_turn() {
    let fake = Fake::start(|n, _| if n <= 4 {
        Reply::Sse(tool_round(&format!("call_{n}"), "entity_read", &format!(r#"{{"spec":"Big:r{n}","props":["t"]}}"#)), 0)
    } else { Reply::Sse(words(&["end"]), 0) });
    let (mut run, port, _dir) = seat_on("oai-trim-win", &fake, &["--fact", "oai_keep=4", "--fact", r#"chat_tools=["entity_read"]"#]);
    for n in 1..=4 {
        let (_, e) = call(port, "entity_write", json!({"spec": format!("Big:r{n}"), "prop": "t", "value": format!("MARKER-R{n}")}));
        assert!(!e, "entity Big:r{n} is written");
    }
    let id = send(port, "go");
    let v = ended(port, &id);
    assert_eq!(v["state"], "done", "{v}");
    let calls = fake.calls();
    assert_eq!(calls, 5, "four tool rounds and one answer");
    let last = fake.body(calls - 1)["messages"].clone();
    let s = last.to_string();
    assert!(last.as_array().unwrap().len() <= 6, "the window bounds the loop: {s}");
    assert!(!s.contains("R1") && !s.contains("R2"), "old rounds are dropped: {s}");
    assert!(s.contains("R4"), "the recent round stays: {s}");
    assert!(terminate(&mut run));
}

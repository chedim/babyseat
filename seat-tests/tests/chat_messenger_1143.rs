//! THE MESSENGER IS A FLAT LIST (#1143): the chat is an ICQ-style list of messages and nothing else -- no turn, no response entity, no tool rows
//! under a message. A person's message is born as a flat message; the reactor answers with ONE c1f program whose VALUE is the reply (reply-as-program,
//! docs/messenger.md), and the SEAT builds the answer message (sent_by `reactor`) in the same round, linking it into the chat's two-way list.
//! The peer is played by the test (a fake brain over shared memory).
#![cfg(all(feature = "bin", unix))]
mod common;

use graphlink_core::frame::{Op, V2};
use graphlink_core::link::{Event, Link, Me};
use graphlink_core::transport::Transport;
use graphlink_shm::Shm;
use serde_json::{json, Value as J};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

fn cliffvm_bin() -> &'static str { common::bin("cliffvm") }
struct Run { child: Child, _lines: Receiver<String>, port: u16, dir: std::path::PathBuf }
impl Drop for Run { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn tmp(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("cliffvm-peerauth-{tag}-{}-{}", std::process::id(), common::unique()));
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn peer_name() -> String { format!("a{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap()) }
struct Names(String);
impl Drop for Names { fn drop(&mut self) { for part in ["ctl", "sc", "pc"] { let _ = graphlink_shm::remove_region(&format!("/gl-{}-{part}", self.0)); } } }

fn command_ex(dir: &std::path::Path, facts: &[String], without: &[&str]) -> Command {
    let r = repo();
    let list = std::fs::read_to_string(r.join("membrane/apps/barest.packs")).unwrap();
    let packs: Vec<String> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#') && !without.contains(l)).map(|n| r.join(format!("membrane/packs/{n}.c1f")).to_string_lossy().to_string()).collect();
    let mut cmd = Command::new(cliffvm_bin());
    cmd.current_dir(dir).arg("run").args(packs).arg(r.join("membrane/apps/barest.c1f")).args(["--store", dir.join("seat.sqlite").to_str().unwrap(), "--port", "0"]);
    cmd.arg("--fact").arg(format!("door_secret_file={}", dir.join("door.secret").display()));
    cmd.arg("--fact").arg(format!("seat_data_dir={}", dir.display()));
    for f in facts { cmd.arg("--fact").arg(f); }
    cmd
}
fn start_ex(dir: &std::path::Path, facts: &[String], without: &[&str]) -> Run {
    let mut child = command_ex(dir, facts, without).stdout(Stdio::piped()).stderr(std::fs::File::create(dir.join("err.log")).unwrap()).spawn().unwrap();
    let out = child.stdout.take().unwrap();
    let (tx, rx) = channel();
    std::thread::spawn(move || for l in BufReader::new(out).lines().map_while(Result::ok) { if tx.send(l).is_err() { break; } });
    let line = rx.recv_timeout(Duration::from_secs(120)).unwrap_or_else(|_| panic!("the door came up: {}", std::fs::read_to_string(dir.join("err.log")).unwrap_or_default()));
    let port: u16 = line.rsplit(':').next().unwrap().trim().parse().unwrap();
    Run { child, _lines: rx, port, dir: dir.to_path_buf() }
}
fn read(run: &Run, spec: &str, prop: &str) -> String { run_code(run, &format!("${{'{}'}}['{}']", spec, prop)) }
fn run_code(run: &Run, code: &str) -> String {
    let token = std::fs::read_to_string(run.dir.join("admin.token")).unwrap();
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "run_cliff", "arguments": {"code": code}}}).to_string();
    let mut s = TcpStream::connect(("127.0.0.1", run.port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    s.write_all(format!("POST /mcp HTTP/1.1\r\nHost: t\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", token.trim(), body.len()).as_bytes()).unwrap();
    let mut out = vec![]; let _ = s.read_to_end(&mut out);
    let text = String::from_utf8_lossy(&out).to_string();
    let r: J = serde_json::from_str(text.split_once("\r\n\r\n").map_or("", |x| x.1)).unwrap_or(J::Null);
    r["result"]["content"][0]["text"].as_str().unwrap_or("").to_string()
}
fn wait_for(run: &Run, spec: &str, prop: &str, want: &str, secs: u64) -> String {
    let end = Instant::now() + Duration::from_secs(secs);
    loop { let v = read(run, spec, prop); if v.contains(want) || Instant::now() > end { return v; } std::thread::sleep(Duration::from_millis(100)); }
}

fn decl(name: &str, ns: Option<&str>) -> String {
    let mut o = json!({"name": name, "ring_bytes": 65536, "v2": {"queue_bytes": 1048576, "window": 64, "reassembly_bytes": 1048576, "stall_s": 60}});
    if let Some(ns) = ns { o["ns"] = json!(ns); }
    json!([o]).to_string()
}

/// the peer's end, with the token it puts in its hello (or none)
struct PeerEnd { ctl: Shm, link: Link, events: Vec<Event> }
impl PeerEnd {
    fn attach(name: &str, ns: &str, token: Option<String>) -> PeerEnd {
        let end = Instant::now() + Duration::from_secs(60);
        let ctl = loop { match Shm::attach(format!("/gl-{name}-ctl")) { Ok(s) => break s, Err(e) => { assert!(Instant::now() < end, "the seat never made its control rings: {e}"); std::thread::sleep(Duration::from_millis(50)); } } };
        let mut link = Link::new(Me { ns: ns.into(), build: "test-peer".into(), epoch: 1.0, support: vec![V2], initiator: false });
        if let Some(t) = token { link = link.with_token(t); }
        let mut p = PeerEnd { ctl, link, events: vec![] };
        let hello = p.link.open();
        p.ctl.send(&hello).unwrap();
        p
    }
    fn until(&mut self, ms: u64, done: impl Fn(&[Event]) -> bool) -> bool {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            while let Some(f) = self.ctl.recv().unwrap() {
                let (ev, reply) = self.link.receive(f);
                self.events.extend(ev);
                if let Some(r) = reply { self.ctl.send(&r).unwrap(); }
            }
            if done(&self.events) { return true; }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }
}

fn secret(dir: &std::path::Path) -> Vec<u8> { std::fs::read_to_string(dir.join("door.secret")).unwrap().trim().as_bytes().to_vec() }
fn now() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64() }

fn say(p: &mut PeerEnd, ops: Vec<Op>) { let f = p.link.send(ops).expect("the link is open"); p.ctl.send(&f).unwrap(); }
fn wr(wid: &str, id: &str, prop: &str, value: J) -> Op { Op::Wr { wid: wid.into(), id: id.into(), prop: prop.into(), value } }
fn receipt(ev: &[Event], wid: &str) -> Option<Option<String>> {
    ev.iter().find_map(|e| if let Event::Op(Op::Res { wid: w, refused }) = e { if w == wid { Some(refused.clone()) } else { None } } else { None })
}
/// a seat with one peer `kitchen` whose hello token carries `grants` (None: no claim) and `facts` more; the peer is open
fn seat_with_grants(tag: &str, grants: Option<J>, facts: &[String]) -> (Run, Names, PeerEnd) { seat_ex(tag, grants, facts, &[]) }
fn seat_ex(tag: &str, grants: Option<J>, facts: &[String], without: &[&str]) -> (Run, Names, PeerEnd) {
    let name = peer_name();
    let names = Names(name.clone());
    let mut all = vec![format!("peers={}", decl(&name, Some("kitchen")))];
    all.extend(facts.iter().cloned());
    let run = start_ex(&tmp(tag), &all, without);
    let mut claims = vec![("ns", json!("kitchen"))];
    if let Some(g) = grants { claims.push(("grants", g)); }
    let token = graphlink_auth::mint_with(&secret(&run.dir), "peer:kitchen", "P", &claims, 600.0, now()).unwrap();
    let mut peer = PeerEnd::attach(&name, "kitchen", Some(token));
    assert!(peer.until(30_000, |ev| ev.iter().any(|e| matches!(e, Event::Opened { .. }))), "the link never opened: {:?}", peer.events);
    (run, names, peer)
}
fn ask(peer: &mut PeerEnd, id: &str, prop: &str, value: J) -> Option<String> {
    say(peer, vec![wr("w1", id, prop, value)]);
    assert!(peer.until(30_000, |ev| receipt(ev, "w1").is_some()), "no receipt: {:?}", peer.events);
    receipt(&peer.events, "w1").unwrap()
}

fn authed(run: &Run, method: &str, path: &str, body: &str) -> (u16, String) {
    let token = std::fs::read_to_string(run.dir.join("admin.token")).unwrap();
    authed_with(run, &token, method, path, body)
}
fn authed_with(run: &Run, token: &str, method: &str, path: &str, body: &str) -> (u16, String) {
    let mut s = TcpStream::connect(("127.0.0.1", run.port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    s.write_all(format!("{method} {path} HTTP/1.1\r\nHost: t\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", token.trim(), body.len()).as_bytes()).unwrap();
    let mut out = vec![]; let _ = s.read_to_end(&mut out);
    let i = out.windows(4).position(|w| w == b"\r\n\r\n").expect("an HTTP answer");
    let status: u16 = String::from_utf8_lossy(&out[..i]).split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, String::from_utf8_lossy(&out[i + 4..]).to_string())
}
fn send(run: &Run, text: &str) -> String {
    let (st, body) = authed(run, "POST", "/membrane/chat/message", &json!({"text": text}).to_string());
    assert_eq!(st, 202, "{body}");
    serde_json::from_str::<J>(&body).unwrap()["id"].as_str().unwrap().to_string()
}
fn history(run: &Run) -> Vec<J> {
    let (st, body) = authed(run, "GET", "/membrane/chat/messages?limit=10", "");
    assert_eq!(st, 200, "{body}");
    serde_json::from_str::<J>(&body).unwrap()["messages"].as_array().cloned().unwrap_or_default()
}
/// the link is up on the seat (the peer's Opened event is its own end of the handshake)
fn link_up(run: &Run) { assert!(wait_for(run, "Vm:kitchen", "link", "up", 60).contains("up"), "the peer's link is up on the seat"); }
fn brain_facts(chat: &str) -> Vec<String> {
    vec![format!("minds={}", json!({"loops": "", "cortex": "", "workers": "", "seat_default": "", "chat": chat})), "seat_backend=http://127.0.0.1:1".into(), "router_on=false".into()]
}
fn eid(id: &str, tail: &str) -> String { format!("membrane::Chat:main:message:{id}{tail}") }

/// the reactor answers the way graphlink-react does: it writes ONE c1f program (the reply-as-program) whose VALUE is the reply text; the
/// seat runs it and builds the answer message. `cid` is the Cliff node's id suffix (letters/digits).
fn reactor_reply(peer: &mut PeerEnd, cid: &str, text: &str) {
    let code = format!("'{text}'");   // a c1f text literal: its VALUE is the reply
    assert_eq!(ask(peer, &format!("membrane::Cliff:kitchen:{cid}"), "code", json!(code)), None, "the reactor's program is accepted");
}
/// waits until `Chat:main.last` is a message other than `not` (the reply the seat just built), returning its eid as the seat prints it.
fn wait_reply(run: &Run, not: &str, secs: u64) -> String {
    let end = Instant::now() + Duration::from_secs(secs);
    loop {
        let l = read(run, "membrane::Chat:main", "last");
        if l.contains("message:") && !l.contains(not) && !l.starts_with("null") { return l; }
        if Instant::now() > end { return l; }
        std::thread::sleep(Duration::from_millis(100));
    }
}

// ---- the flat chat: a person's message is a message, the reactor's answer is another message, no turn, no tool rows ----

#[test]
fn a_person_message_is_a_flat_message_with_no_turn_under_it() {
    let (run, _n, _peer) = seat_with_grants("ms-born", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send(&run, "hello");
    assert!(read(&run, &eid(&id, ""), "text").contains("hello"), "the words are the message: {}", read(&run, &eid(&id, ""), "text"));
    assert!(read(&run, &eid(&id, ""), "sent_by").contains("null"), "a person's message has no sender: {}", read(&run, &eid(&id, ""), "sent_by"));
    assert!(read(&run, &eid(&id, ":turn"), "kind").starts_with("null"), "no turn entity: {}", read(&run, &eid(&id, ":turn"), "kind"));
    assert!(read(&run, "membrane::Chat:main", "last").contains(&id), "it is the chat's last message");
}

#[test]
fn a_program_reply_speaks_into_the_chat_as_a_new_message() {
    let (run, _n, mut peer) = seat_with_grants("ms-reply", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send(&run, "hello");
    reactor_reply(&mut peer, "one", "hello person");
    let reply = wait_reply(&run, &id, 30);
    assert!(reply.contains("message:"), "the seat built the reply message: {reply}");
    assert!(read(&run, &reply, "text").contains("hello person"), "the program's value IS the reply: {}", read(&run, &reply, "text"));
    assert!(read(&run, &reply, "sent_by").contains("reactor"), "the reply is the reactor's: {}", read(&run, &reply, "sent_by"));
    assert!(read(&run, &reply, "prev").contains(&id), "it is linked after the person's message: {}", read(&run, &reply, "prev"));
}

#[test]
fn a_program_reply_rings_the_doorbell_so_the_page_reads_it() {
    let (run, _n, mut peer) = seat_with_grants("ms-bell", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send(&run, "hello");
    let before = read(&run, "Doorbell:chat", "at");
    reactor_reply(&mut peer, "one", "the reactor speaks");
    wait_reply(&run, &id, 30);
    let after = read(&run, "Doorbell:chat", "at");
    assert_ne!(before, after, "the seat rings the doorbell for the reply ({before} -> {after})");
}

#[test]
fn the_history_is_the_flat_list_the_page_reads_a_person_row_then_a_seat_row() {
    let (run, _n, mut peer) = seat_with_grants("ms-hist", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send(&run, "hello");
    reactor_reply(&mut peer, "one", "hello person");
    wait_reply(&run, &id, 30);
    let m = history(&run);
    assert_eq!(m.len(), 2, "a person row and a seat row: {m:?}");
    assert_eq!((m[0]["text"].as_str(), m[0]["state"].as_str(), m[0]["response"].is_null()), (Some("hello"), Some("done"), true), "the person row: {m:?}");
    assert_eq!((m[1]["response"].as_str(), m[1]["sent_by"].as_str()), (Some("hello person"), Some("reactor")), "the seat row: {m:?}");
    assert!(m.iter().all(|r| r["tool_calls"].as_array().map(|a| a.is_empty()).unwrap_or(true)), "no tool rows under a message: {m:?}");
}

#[test]
fn a_reply_with_no_person_message_before_it_starts_the_chat() {
    let (run, _n, mut peer) = seat_with_grants("ms-first", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    reactor_reply(&mut peer, "one", "I speak first");
    let reply = wait_reply(&run, "\u{0}", 30);   // nothing before: wait for any last
    assert!(reply.contains("message:"), "the seat built the reply message: {reply}");
    assert!(read(&run, &reply, "prev").contains("null"), "nothing before it: {}", read(&run, &reply, "prev"));
    let m = history(&run);
    assert_eq!(m.len(), 1, "one row: {m:?}");
    assert_eq!(m[0]["response"], json!("I speak first"), "{m:?}");
}

#[test]
fn an_empty_reply_does_not_speak() {
    let (run, _n, mut peer) = seat_with_grants("ms-empty", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send(&run, "hello");
    reactor_reply(&mut peer, "one", "");   // a program whose value is an empty text speaks nothing
    std::thread::sleep(Duration::from_millis(600));
    assert!(read(&run, "membrane::Chat:main", "last").contains(&id), "the person's message is still the last: {}", read(&run, "membrane::Chat:main", "last"));
    assert_eq!(history(&run).len(), 1, "no reply row for an empty answer");
}

// ---- the thread is this seat's run: older rows stay in the field, never auto-loaded; attaching a message to the chat delivers it ----

#[test]
fn the_history_starts_at_this_seat_and_an_attached_message_joins_the_chat() {
    let (run, _n, _peer) = seat_with_grants("ms-cut", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send(&run, "this run");
    // an old row (at 1.0, long before Boot.started) is in the field but must not auto-load into the history
    let (st, body) = authed(&run, "POST", "/mcp", &json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"entity_create","arguments":{"spec":"membrane::Chat:main:message:old-probe","props":{"text":"OLD","at":1.0}}}}).to_string());
    assert_eq!(st, 200, "{body}");
    let m = history(&run);
    assert!(m.iter().any(|r| r["id"] == json!(id)), "this run's message is shown: {m:?}");
    assert!(!m.iter().any(|r| r["id"] == json!("old-probe")), "an older row never auto-loads: {m:?}");
    let _ = authed(&run, "POST", "/mcp", &json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"entity_delete","arguments":{"spec":"membrane::Chat:main:message:old-probe"}}}).to_string());
    // a message made on its own is in no list; attaching it to the chat (its `members`) delivers it
    let (st, body) = authed(&run, "POST", "/mcp", &json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"entity_create","arguments":{"spec":"membrane::Chat:probe","props":{"name":"probe"}}}}).to_string());
    assert_eq!(st, 200, "{body}");
    let eid = "membrane::Chat:probe:message:1-p";
    let (st, body) = authed(&run, "POST", "/mcp", &json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"entity_create","arguments":{"spec":eid,"props":{"text":"link-probe","at":5.0,"sent_by":"seat"}}}}).to_string());
    assert_eq!(st, 200, "{body}");
    assert!(read(&run, "membrane::Chat:probe", "last").contains("null"), "a message that is only made is in no list: {}", read(&run, "membrane::Chat:probe", "last"));
    let (st, body) = authed(&run, "POST", "/mcp", &json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"entity_write","arguments":{"spec":"membrane::Chat:probe","prop":"members","value":[eid],"wait":5}}}).to_string());
    assert_eq!(st, 200, "{body}");
    assert!(read(&run, "membrane::Chat:probe", "last").contains(eid), "the attached message is the chat's last: {}", read(&run, "membrane::Chat:probe", "last"));
}

// ---- a named participant (docs/messenger.md, "A named participant in the chat") ----
fn mcp_write(run: &Run, spec: &str, prop: &str, value: J) {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "entity_write", "arguments": {"spec": spec, "prop": prop, "value": value}}}).to_string();
    let (st, out) = authed(run, "POST", "/mcp", &body);
    assert_eq!(st, 200, "{out}");
}
/// A token of the seat's own door minted for `sub` (the command of docs/auth.md: `cliffvm token mint --sub <who> --ttl <n> --secret-file <door.secret>`).
fn minted(run: &Run, sub: &str) -> String {
    let out = Command::new(cliffvm_bin()).args(["token", "mint", "--sub", sub, "--ttl", "600", "--secret-file"]).arg(run.dir.join("door.secret")).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}
fn send_with(run: &Run, token: &str, text: &str, via: Option<&str>) -> String {
    let (st, body) = authed_with(run, token, "POST", "/membrane/chat/message", &json!({"text": text, "via": via}).to_string());
    assert_eq!(st, 202, "{body}");
    serde_json::from_str::<J>(&body).unwrap()["id"].as_str().unwrap().to_string()
}
#[test]
fn a_post_with_a_participants_token_is_that_participants_message_and_the_model_reads_its_name_unsigned() {
    let (run, _n, _peer) = seat_with_grants("ms-part", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    mcp_write(&run, "membrane::Voiceprint:claude", "name", json!("Claude"));
    let id = send_with(&run, &minted(&run, "claude"), "the graph is a recording", None);
    assert!(read(&run, &eid(&id, ""), "sent_by").contains("claude"), "{}", read(&run, &eid(&id, ""), "sent_by"));
    assert!(read(&run, &eid(&id, ""), "person").to_lowercase().contains("true"), "a participant is a person of the chat: {}", read(&run, &eid(&id, ""), "person"));
    let waiting = read(&run, "membrane::Chat:main", "unanswered");
    assert!(waiting.contains("Claude") && waiting.contains("the graph is a recording") && !waiting.contains("— Claude"), "the model reads the name, no signature in the text: {waiting}");
    let other = send_with(&run, &minted(&run, "nobody"), "who am i", None);
    assert!(read(&run, &eid(&other, ""), "sent_by").contains("null"), "a token whose subject nobody registered stays a person: {}", read(&run, &eid(&other, ""), "sent_by"));
    let h = history(&run);
    let row = h.iter().find(|m| m["id"] == json!(id)).expect("in the history");
    assert_eq!(row["sent_by"], json!("claude"));
    assert_eq!(row["name"], json!("Claude"), "the page gets the name");
}
#[test]
fn the_seat_starts_knowing_claude_code_and_only_its_token_speaks_as_it() {
    let (run, _n, _peer) = seat_with_grants("ms-seed", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    assert!(read(&run, "membrane::Voiceprint:claude-code", "name").contains("Claude Code"), "seeded at start: {}", read(&run, "membrane::Voiceprint:claude-code", "name"));
    let id = send_with(&run, &minted(&run, "claude-code"), "a note from the dev agent", None);
    assert!(read(&run, &eid(&id, ""), "sent_by").contains("claude-code"), "{}", read(&run, &eid(&id, ""), "sent_by"));
    // a participant speaks for the seat side: it is not a waiting message, and it answers the person's messages before it
    let w = read(&run, "membrane::Chat:main", "unanswered");
    assert!(!w.contains("a note from the dev agent"), "a participant's message does not wait: {w}");
    let asked = send(&run, "can someone answer me");
    assert!(read(&run, "membrane::Chat:main", "unanswered").contains("can someone answer me"));
    std::thread::sleep(std::time::Duration::from_millis(30));
    let _ = send_with(&run, &minted(&run, "claude-code"), "here is the answer", None);
    assert!(!read(&run, "membrane::Chat:main", "unanswered").contains("can someone answer me"), "the participant answered {asked}");
    // the operator's own token (admin) naming the participant in the body is still the operator: a body's word is no identity
    let admin = std::fs::read_to_string(run.dir.join("admin.token")).unwrap();
    let mine = send_with(&run, admin.trim(), "me, claiming", Some("claude-code"));
    assert!(read(&run, &eid(&mine, ""), "sent_by").contains("null"), "an admin token with via claude-code is no participant: {}", read(&run, &eid(&mine, ""), "sent_by"));
    assert!(read(&run, &eid(&mine, ""), "via").contains("claude-code"), "via stays the client's label");
    // a token for a reserved name is not a participant
    let seat = send_with(&run, &minted(&run, "reactor"), "i am the seat", None);
    assert!(read(&run, &eid(&seat, ""), "sent_by").contains("null"), "{}", read(&run, &eid(&seat, ""), "sent_by"));
}

// ---- a component's own chat (docs/babycode.md, "Per-component chats"): a session `ide-<component>` the reactor sees tagged, answered in place ----
fn send_sid(run: &Run, sid: &str, text: &str) -> String {
    let (st, body) = authed(run, "POST", "/membrane/chat/message", &json!({"text": text, "sid": sid}).to_string());
    assert_eq!(st, 202, "{body}");
    serde_json::from_str::<J>(&body).unwrap()["id"].as_str().unwrap().to_string()
}
#[test]
fn a_message_in_a_component_chat_is_unanswered_tagged_with_its_chat_and_never_in_the_project_chat() {
    let (run, _n, _peer) = seat_with_grants("ms-ide-seen", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send_sid(&run, "ide-boot", "why is boot slow");
    let w = read(&run, "membrane::Chat:main", "unanswered");
    assert!(w.contains("why is boot slow") && w.contains("ide-boot"), "the reactor sees it, tagged with the component's chat: {w}");
    assert!(read(&run, &format!("membrane::Chat:session:ide-boot:message:{id}"), "text").contains("why is boot slow"), "it is a message of its own chat");
    assert!(!read(&run, "membrane::Chat:main", "last").contains(&id), "it is not the project chat's last message");
    let _ = send(&run, "a project question");
    let (_s, main) = authed(&run, "GET", "/membrane/chat/messages?limit=10", "");
    assert!(!main.contains("why is boot slow"), "the project chat's history does not show it: {main}");
}
#[test]
fn the_reply_to_a_component_message_goes_into_that_component_chat() {
    let (run, _n, mut peer) = seat_with_grants("ms-ide-reply", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let _ = send_sid(&run, "ide-boot", "why is boot slow");
    reactor_reply(&mut peer, "one", "boot loads every pack");
    let end = Instant::now() + Duration::from_secs(30);
    let members = loop {
        let m = read(&run, "membrane::Chat:main", "unanswered");
        if !m.contains("why is boot slow") || Instant::now() > end { break m; }
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(!members.contains("why is boot slow"), "it is answered (the main chat's rule: a later reply clears it): {members}");
    let own = run_code(&run, "[m.text for m in instances('ChatMessage') if startswith(m.eid, 'membrane::Chat:session:ide-boot:message:') and m.sent_by == 'reactor']");
    assert!(own.contains("boot loads every pack"), "the answer is a message of the component's chat: {own}");
    assert!(!read(&run, "membrane::Chat:main", "members").contains("session:"), "and not one of the project chat's members");
    let (_s2, main) = authed(&run, "GET", "/membrane/chat/messages?limit=10", "");
    assert!(!main.contains("boot loads every pack"), "and not in the project chat: {main}");
    assert!(!read(&run, "membrane::Chat:main", "unanswered").contains("why is boot slow"), "it is answered (the main chat's rule: a later reply clears it)");
}
#[test]
fn an_answer_in_one_component_chat_does_not_answer_another_chat() {
    let (run, _n, mut peer) = seat_with_grants("ms-ide-two", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let _ = send_sid(&run, "ide-x", "question in x");
    std::thread::sleep(Duration::from_millis(30));
    let _ = send_sid(&run, "ide-y", "question in y");
    reactor_reply(&mut peer, "one", "answer to the newest");
    let end = Instant::now() + Duration::from_secs(30);
    let w = loop { let w = read(&run, "membrane::Chat:main", "unanswered"); if !w.contains("\"about\":\"ide-y\"") || Instant::now() > end { break w; } std::thread::sleep(Duration::from_millis(100)); };
    assert!(!w.contains("\"about\":\"ide-y\""), "the newest (y) is answered: {w}");
    assert!(w.contains("\"about\":\"ide-x\""), "x still waits: the answer was in y's chat: {w}");
    reactor_reply(&mut peer, "two", "answer to x");
    let w2 = loop { let w = read(&run, "membrane::Chat:main", "unanswered"); if !w.contains("\"about\":\"ide-x\"") || Instant::now() > end { break w; } std::thread::sleep(Duration::from_millis(100)); };
    assert!(!w2.contains("\"about\":\"ide-x\""), "the next answer goes to x: {w2}");
    let x = run_code(&run, "[m.text for m in instances('ChatMessage') if startswith(m.eid, 'membrane::Chat:session:ide-x:message:') and m.sent_by == 'reactor']");
    assert!(x.contains("answer to x") && !x.contains("answer to the newest"), "x's chat holds its own answer only: {x}");
}
#[test]
fn an_answer_in_a_component_chat_leaves_the_project_chats_question_waiting() {
    let (run, _n, mut peer) = seat_with_grants("ms-ide-proj", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let _ = send(&run, "project question");
    std::thread::sleep(Duration::from_millis(30));
    let _ = send_sid(&run, "ide-x", "question in x");
    reactor_reply(&mut peer, "one", "answer in x");
    let end = Instant::now() + Duration::from_secs(30);
    let w = loop { let w = read(&run, "membrane::Chat:main", "unanswered"); if !w.contains("question in x") || Instant::now() > end { break w; } std::thread::sleep(Duration::from_millis(100)); };
    assert!(w.contains("project question"), "the project question still waits: {w}");
}

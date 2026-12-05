//! THE LOOP IS THE CHAT (#1143, operator 2026-11-19: "the loop was replacing the default chat routing"): when the minds name a brain peer for the chat (`Minds:seat.chat` = the peer's namespace), a message starts NO turn on any rung
//! (no claude Command, no LlmRequest); the peer answers by WRITING the message's answer entity, and the unchanged page route shows a done turn. Plus the clifflet runner for peers (`Cliff:<ns>:<id>.code` -> `result` / `error`).
//! The peer is played by the test (a fake brain over shared memory). Needs cliffvm 0.3.2 (the engine that reads the grants claim).
#![cfg(all(feature = "bin", unix))]
mod common;

use graphlink_core::frame::{Op, VERSION};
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

fn command(dir: &std::path::Path, facts: &[String]) -> Command { command_ex(dir, facts, &[]) }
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
fn start(dir: &std::path::Path, facts: &[String]) -> Run { start_ex(dir, facts, &[]) }
fn start_ex(dir: &std::path::Path, facts: &[String], without: &[&str]) -> Run {
    let mut child = command_ex(dir, facts, without).stdout(Stdio::piped()).stderr(std::fs::File::create(dir.join("err.log")).unwrap()).spawn().unwrap();
    let out = child.stdout.take().unwrap();
    let (tx, rx) = channel();
    std::thread::spawn(move || for l in BufReader::new(out).lines().map_while(Result::ok) { if tx.send(l).is_err() { break; } });
    let line = rx.recv_timeout(Duration::from_secs(120)).unwrap_or_else(|_| panic!("the door came up: {}", std::fs::read_to_string(dir.join("err.log")).unwrap_or_default()));
    let port: u16 = line.rsplit(':').next().unwrap().trim().parse().unwrap();
    Run { child, _lines: rx, port, dir: dir.to_path_buf() }
}
fn read(run: &Run, spec: &str, prop: &str) -> String {
    let token = std::fs::read_to_string(run.dir.join("admin.token")).unwrap();
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "run_cliff", "arguments": {"code": format!("${{'{}'}}['{}']", spec, prop)}}}).to_string();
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
    let mut o = json!({"name": name, "ring_bytes": 65536, "slots": 64, "key_cap": 128, "val_cap": 1024, "spins": 1_000_000, "depth": 32});
    if let Some(ns) = ns { o["ns"] = json!(ns); }
    json!([o]).to_string()
}

/// the peer's end, with the token it puts in its hello (or none)
struct PeerEnd { ctl: Shm, link: Link, events: Vec<Event> }
impl PeerEnd {
    fn attach(name: &str, ns: &str, token: Option<String>) -> PeerEnd {
        let end = Instant::now() + Duration::from_secs(60);
        let ctl = loop { match Shm::attach(format!("/gl-{name}-ctl")) { Ok(s) => break s, Err(e) => { assert!(Instant::now() < end, "the seat never made its control rings: {e}"); std::thread::sleep(Duration::from_millis(50)); } } };
        let mut link = Link::new(Me { ns: ns.into(), build: "test-peer".into(), epoch: 1.0, support: vec![VERSION], initiator: false });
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
fn put(run: &Run, eid: &str, prop: &str, v: J) {
    let token = std::fs::read_to_string(run.dir.join("admin.token")).unwrap();
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "entity_write", "arguments": {"spec": eid, "prop": prop, "value": v}}}).to_string();
    let mut s = TcpStream::connect(("127.0.0.1", run.port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    s.write_all(format!("POST /mcp HTTP/1.1\r\nHost: t\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", token.trim(), body.len()).as_bytes()).unwrap();
    let mut out = vec![]; let _ = s.read_to_end(&mut out);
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
fn view(run: &Run, id: &str) -> J {
    let (st, body) = authed(run, "GET", &format!("/membrane/chat/message/{id}"), "");
    assert_eq!(st, 200, "{body}");
    serde_json::from_str(&body).unwrap()
}
fn page_row(run: &Run, id: &str) -> J {
    let (st, body) = authed(run, "GET", "/membrane/chat/messages?limit=5", "");
    assert_eq!(st, 200, "{body}");
    let v: J = serde_json::from_str(&body).unwrap();
    v["messages"].as_array().unwrap().iter().find(|m| m["id"] == id).cloned().unwrap_or(J::Null)
}
fn state_is(run: &Run, id: &str, want: &str, secs: u64) -> J {
    let end = Instant::now() + Duration::from_secs(secs);
    loop { let v = view(run, id); if v["state"] == want || Instant::now() > end { return v; } std::thread::sleep(Duration::from_millis(100)); }
}
/// the seat has seen the peer's link come up (the peer's Opened event is its own end of the handshake)
fn link_up(run: &Run) { assert!(wait_for(run, "Vm:kitchen", "link", "up", 60).contains("up"), "the peer's link is up on the seat"); }
fn brain_facts(chat: &str) -> Vec<String> {
    vec![format!("minds={}", json!({"loops": "", "cortex": "", "workers": "", "seat_default": "", "chat": chat})), "seat_backend=http://127.0.0.1:1".into(), "router_on=false".into()]
}
fn eid(id: &str, tail: &str) -> String { format!("membrane::Chat:main:message:{id}{tail}") }


// ---- THE MESSENGER (#1143, operator 2026-12-03): the chat is a flat list of messages and nothing more -- no turn, no response, no tool rows under a message. Each side marks what it was given:
// the reactor marks a message babyseat made `delivered`; babyseat marks a message the reactor made `delivered`. An answer is just another message.

#[test]
fn a_person_message_is_born_pending_and_has_no_turn_under_it() {
    let (run, _n, _peer) = seat_with_grants("ms-born", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send(&run, "hello");
    assert!(read(&run, &eid(&id, ""), "pending").to_lowercase().contains("true"), "a message nobody has marked is pending: {}", read(&run, &eid(&id, ""), "pending"));
    assert_eq!(read(&run, &eid(&id, ""), "delivered"), format!("null: absent: {}.delivered", eid(&id, "")), "no mark yet: the property is absent");
    assert!(read(&run, &eid(&id, ":turn"), "kind").starts_with("null"), "no turn entity: {}", read(&run, &eid(&id, ":turn"), "kind"));
}

#[test]
fn the_reactor_marks_a_person_message_delivered() {
    let (run, _n, mut peer) = seat_with_grants("ms-mark", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send(&run, "hello");
    assert_eq!(ask(&mut peer, &eid(&id, ""), "delivered", json!(true)), None, "the reactor may write the mark");
    assert!(wait_for(&run, &eid(&id, ""), "delivered", "True", 30).contains("True"));
    assert!(read(&run, &eid(&id, ""), "pending").to_lowercase().contains("false"), "marked: not pending any more");
}

#[test]
fn a_message_the_reactor_writes_joins_the_flat_chat_and_babyseat_marks_it_delivered() {
    let (run, _n, mut peer) = seat_with_grants("ms-reply", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send(&run, "hello");
    let rid = format!("{}-r1", id);
    assert_eq!(ask(&mut peer, &eid(&rid, ""), "text", json!("hello person")), None);
    assert_eq!(ask(&mut peer, &eid(&rid, ""), "sent_by", json!("reactor")), None);
    assert!(wait_for(&run, &eid(&rid, ""), "delivered", "True", 30).contains("True"), "babyseat marks what the reactor wrote");
    assert!(read(&run, "membrane::Chat:main", "last").contains(&rid), "it is the chat's last message: {}", read(&run, "membrane::Chat:main", "last"));
    assert!(read(&run, &eid(&rid, ""), "prev").contains(&id), "after the person's message: {}", read(&run, &eid(&rid, ""), "prev"));
}

#[test]
fn a_reactor_message_rings_the_doorbell_so_the_page_reads_it() {
    // a page subscribed to `Doorbell:chat.at` reads the history only when it changes; a reactor message is born `delivered`, which does NOT fire the delivered setter, so the adopt setter must ring it
    let (run, _n, mut peer) = seat_with_grants("ms-bell", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send(&run, "hello");
    let before = read(&run, "Doorbell:chat", "at");
    let r1 = format!("{id}-r1");
    reactor_says(&mut peer, &r1, "the reactor speaks");
    wait_for(&run, &eid(&r1, ""), "delivered", "True", 30);
    let after = read(&run, "Doorbell:chat", "at");
    assert_ne!(before, after, "the reactor's message rings the doorbell ({before} -> {after})");
}

#[test]
fn the_history_is_the_flat_list_the_page_reads_a_person_row_then_a_seat_row() {
    let (run, _n, mut peer) = seat_with_grants("ms-hist", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send(&run, "hello");
    let rid = format!("{}-r1", id);
    assert_eq!(ask(&mut peer, &eid(&id, ""), "delivered", json!(true)), None);
    assert_eq!(ask(&mut peer, &eid(&rid, ""), "text", json!("hello person")), None);
    assert_eq!(ask(&mut peer, &eid(&rid, ""), "sent_by", json!("reactor")), None);
    wait_for(&run, &eid(&rid, ""), "delivered", "True", 30);
    let (st, body) = authed(&run, "GET", "/membrane/chat/messages?limit=5", "");
    assert_eq!(st, 200, "{body}");
    let v: J = serde_json::from_str(&body).unwrap();
    let m = v["messages"].as_array().expect("messages");
    assert_eq!(m.len(), 2, "{body}");
    assert_eq!((m[0]["text"].as_str(), m[0]["state"].as_str(), m[0]["response"].is_null()), (Some("hello"), Some("done"), true), "the person row, delivered: {body}");
    assert_eq!((m[1]["text"].as_str(), m[1]["response"].as_str(), m[1]["sent_by"].as_str()), (Some(""), Some("hello person"), Some("reactor")), "the seat row: {body}");
    assert!(m.iter().all(|r| r["tool_calls"].as_array().map(|a| a.is_empty()).unwrap_or(true)), "no tool rows under a message: {body}");
}

/// the reactor writes a message the way graphlink-react does: its text, then its sender (the id is the person's id + `-r<n>`)
fn reactor_says(peer: &mut PeerEnd, id: &str, text: &str) {
    assert_eq!(ask(peer, &eid(id, ""), "text", json!(text)), None);
    assert_eq!(ask(peer, &eid(id, ""), "sent_by", json!("reactor")), None);
}

#[test]
fn two_reactor_messages_in_a_row_are_linked_one_after_the_other() {
    let (run, _n, mut peer) = seat_with_grants("ms-two", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send(&run, "hello");
    let (r1, r2) = (format!("{id}-r1"), format!("{id}-r2"));
    reactor_says(&mut peer, &r1, "first");
    wait_for(&run, &eid(&r1, ""), "delivered", "True", 30);
    reactor_says(&mut peer, &r2, "second");
    wait_for(&run, &eid(&r2, ""), "delivered", "True", 30);
    assert!(read(&run, "membrane::Chat:main", "last").contains(&r2), "the last is the second: {}", read(&run, "membrane::Chat:main", "last"));
    assert!(read(&run, &eid(&r2, ""), "prev").contains(&r1), "second after first: {}", read(&run, &eid(&r2, ""), "prev"));
    assert!(read(&run, &eid(&r1, ""), "prev").contains(&id), "first after the person's: {}", read(&run, &eid(&r1, ""), "prev"));
    assert!(read(&run, &eid(&id, ""), "next").contains(&r1), "the person's message points on to the first: {}", read(&run, &eid(&id, ""), "next"));
    assert!(read(&run, &eid(&r1, ""), "next").contains(&r2), "the first points on to the second: {}", read(&run, &eid(&r1, ""), "next"));
    assert!(read(&run, &eid(&r2, ""), "next").starts_with("null"), "nothing after the last: {}", read(&run, &eid(&r2, ""), "next"));
    let (_, body) = authed(&run, "GET", "/membrane/chat/messages?limit=5", "");
    let v: J = serde_json::from_str(&body).unwrap();
    let order: Vec<&str> = v["messages"].as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap()).collect();
    assert_eq!(order, vec![id.as_str(), r1.as_str(), r2.as_str()], "the history keeps the order: {body}");
}

#[test]
fn a_reactor_message_with_no_person_message_before_it_starts_the_chat() {
    let (run, _n, mut peer) = seat_with_grants("ms-first", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    reactor_says(&mut peer, "1796000000000-00000001-r1", "I speak first");
    assert!(wait_for(&run, &eid("1796000000000-00000001-r1", ""), "delivered", "True", 30).contains("True"));
    assert!(read(&run, "membrane::Chat:main", "last").contains("1796000000000-00000001-r1"));
    assert!(read(&run, &eid("1796000000000-00000001-r1", ""), "prev").starts_with("null"), "nothing before it: {}", read(&run, &eid("1796000000000-00000001-r1", ""), "prev"));
    let (_, body) = authed(&run, "GET", "/membrane/chat/messages?limit=5", "");
    let v: J = serde_json::from_str(&body).unwrap();
    assert_eq!(v["messages"].as_array().unwrap().len(), 1, "{body}");
    assert_eq!(v["messages"][0]["response"], json!("I speak first"), "{body}");
}

#[test]
fn a_message_the_reactor_writes_again_is_not_linked_twice() {
    let (run, _n, mut peer) = seat_with_grants("ms-again", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send(&run, "hello");
    let r1 = format!("{id}-r1");
    reactor_says(&mut peer, &r1, "once");
    wait_for(&run, &eid(&r1, ""), "delivered", "True", 30);
    assert_eq!(ask(&mut peer, &eid(&r1, ""), "text", json!("once, said again")), None);
    assert_eq!(ask(&mut peer, &eid(&r1, ""), "sent_by", json!("reactor")), None);
    std::thread::sleep(Duration::from_millis(500));
    assert!(read(&run, "membrane::Chat:main", "last").contains(&r1));
    assert!(read(&run, &eid(&r1, ""), "prev").contains(&id), "still after the person's message: {}", read(&run, &eid(&r1, ""), "prev"));
    assert!(read(&run, &eid(&r1, ""), "next").starts_with("null"), "it did not link itself to itself: {}", read(&run, &eid(&r1, ""), "next"));
    let (_, body) = authed(&run, "GET", "/membrane/chat/messages?limit=5", "");
    let v: J = serde_json::from_str(&body).unwrap();
    assert_eq!(v["messages"].as_array().unwrap().len(), 2, "one row for it: {body}");
}

#[test]
fn a_reactor_write_with_no_words_is_not_a_message() {
    let (run, _n, mut peer) = seat_with_grants("ms-empty", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send(&run, "hello");
    let r1 = format!("{id}-r1");
    assert_eq!(ask(&mut peer, &eid(&r1, ""), "sent_by", json!("reactor")), None, "a sender and no text");
    assert_eq!(ask(&mut peer, &eid(&r1, ""), "text", json!("")), None, "empty text");
    std::thread::sleep(Duration::from_millis(500));
    assert!(read(&run, "membrane::Chat:main", "last").contains(&id) && !read(&run, "membrane::Chat:main", "last").contains(&r1), "not the chat's last: {}", read(&run, "membrane::Chat:main", "last"));
    let (_, body) = authed(&run, "GET", "/membrane/chat/messages?limit=5", "");
    let v: J = serde_json::from_str(&body).unwrap();
    assert_eq!(v["messages"].as_array().unwrap().len(), 1, "only the person's message is in the chat: {body}");
}

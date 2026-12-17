//! THE MESSENGER IS A FLAT LIST (#1143): the chat is an ICQ-style list of messages and nothing else -- no turn, no response entity, no tool rows
//! under a message. A person's message is born as a flat message; the reactor answers with ONE c1f program whose VALUE is the reply (reply-as-program,
//! docs/messenger.md), and the SEAT builds the answer message (sent_by `reactor`) in the same round, linking it into the chat's two-way list.
//! The peer is played by the test (a fake brain over shared memory).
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

// ---- the thread is this seat's run: older rows stay in the field, never auto-loaded; Chat.post makes an id when none is given ----

#[test]
fn the_history_starts_at_this_seat_and_post_makes_an_id_when_none_is_given() {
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
    // Chat.post with no id makes one from the clock (the empty-id refusal that made Memo write the pointers by hand)
    let (st, body) = authed(&run, "POST", "/mcp", &json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"entity_create","arguments":{"spec":"membrane::Chat:probe","props":{"name":"probe"}}}}).to_string());
    assert_eq!(st, 200, "{body}");
    let (st, body) = authed(&run, "POST", "/mcp", &json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"entity_write","arguments":{"spec":"membrane::Chat:probe","prop":"post","value":{"text":"post-probe"},"wait":5}}}).to_string());
    assert_eq!(st, 200, "{body}");
    let last = read(&run, "membrane::Chat:probe", "last");
    assert!(last.contains("-p"), "the id was made from the clock: {last}");
    let eid = last.split_whitespace().last().unwrap_or("").to_string();
    assert!(read(&run, &eid, "text").contains("post-probe"), "the message carries the text: {eid}");
    assert!(read(&run, &eid, "sent_by").contains("seat"), "an absent by is the seat, never the person: {}", read(&run, &eid, "sent_by"));
}

// ---- a reply is stamped with when its turn BEGAN: a turn already running when the person wrote cannot answer that message ----

/// the reactor answers as above but first tells the seat when its turn began (`turn_at`, epoch seconds), so the reply is stamped with that time.
fn reactor_reply_from_turn(peer: &mut PeerEnd, cid: &str, text: &str, turn_at: f64) {
    assert_eq!(ask(peer, &format!("membrane::Cliff:kitchen:{cid}"), "turn_at", json!(turn_at)), None, "the turn's start is accepted");
    reactor_reply(peer, cid, text);
}
fn at_of(run: &Run, eid: &str) -> f64 { read(run, eid, "at").trim().trim_matches('"').parse().unwrap_or(f64::NAN) }

#[test]
fn a_reply_is_stamped_with_the_time_its_turn_began() {
    let (run, _n, mut peer) = seat_with_grants("ms-turnat", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send(&run, "hello");
    let said = at_of(&run, &eid(&id, ""));
    reactor_reply_from_turn(&mut peer, "one", "words from an idle turn", said - 5.0);
    let reply = wait_reply(&run, &id, 30);
    assert!(read(&run, &reply, "text").contains("words from an idle turn"), "{}", read(&run, &reply, "text"));
    assert!((at_of(&run, &reply) - (said - 5.0)).abs() < 1e-6, "the reply carries its turn's start ({}), not the time it was written ({})", said - 5.0, at_of(&run, &reply));
}

#[test]
fn a_reply_from_a_turn_that_began_before_the_message_does_not_answer_it() {
    let (run, _n, mut peer) = seat_with_grants("ms-notans", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send(&run, "are you there?");
    let said = at_of(&run, &eid(&id, ""));
    reactor_reply_from_turn(&mut peer, "one", "idle chatter from a turn that began earlier", said - 5.0);
    let reply = wait_reply(&run, &id, 30);
    assert!(read(&run, &reply, "text").contains("idle chatter"), "the reply was written (it is the chat's last message): {}", read(&run, &reply, "text"));
    let u = read(&run, "Vm:kitchen", "unprocessed");
    assert!(u.contains(&id), "the person's message is still unprocessed: {u}");
}

#[test]
fn a_reply_from_a_turn_that_began_after_the_message_answers_it() {
    let (run, _n, mut peer) = seat_with_grants("ms-ans", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send(&run, "are you there?");
    let said = at_of(&run, &eid(&id, ""));
    reactor_reply_from_turn(&mut peer, "one", "yes", said + 1.0);
    wait_reply(&run, &id, 30);
    let u = read(&run, "Vm:kitchen", "unprocessed");
    assert!(u.starts_with("null"), "answered: {u}");
}

#[test]
fn a_reply_with_no_turn_start_is_stamped_with_the_clock_and_answers_the_message() {
    let (run, _n, mut peer) = seat_with_grants("ms-noturn", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let id = send(&run, "hello");
    reactor_reply(&mut peer, "one", "hello person");
    wait_reply(&run, &id, 30);
    assert!(read(&run, "Vm:kitchen", "unprocessed").starts_with("null"), "an answer written after the message is stamped after it: {}", read(&run, "Vm:kitchen", "unprocessed"));
}

// ---- the mind's WAKE-UP: `Vm:<ns>.unprocessed` is an uncovered getter, its change is a SIGNAL pushed to the peer that subscribed ----

fn subscribe(peer: &mut PeerEnd) { say(peer, vec![Op::Signals { since: 0.0 }]); }
/// the texts the seat has signalled for `Vm:kitchen.unprocessed` so far, in order (a null value shows as "-")
fn signalled(ev: &[Event]) -> Vec<String> {
    ev.iter().filter_map(|e| match e {
        Event::Op(Op::Signal { eid, prop, value, .. }) if eid == "Vm:kitchen" && prop == "unprocessed" => Some(value["text"].as_str().unwrap_or("-").to_string()),
        _ => None,
    }).collect()
}
fn heard(peer: &mut PeerEnd, text: &str) -> bool { let t = text.to_string(); peer.until(60_000, move |ev| signalled(ev).iter().any(|x| *x == t)) }

#[test]
fn every_person_message_is_signalled_to_the_mind_even_while_the_one_before_is_unanswered() {
    let (run, _n, mut peer) = seat_with_grants("ms-sig", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    subscribe(&mut peer);
    send(&run, "first");
    assert!(heard(&mut peer, "first"), "the first message is signalled: {:?}", signalled(&peer.events));
    send(&run, "second");
    assert!(heard(&mut peer, "second"), "the second one too, while the first is still unanswered: {:?}", signalled(&peer.events));
}

#[test]
fn a_message_written_after_an_idle_turns_late_reply_is_signalled() {
    let (run, _n, mut peer) = seat_with_grants("ms-sig2", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    subscribe(&mut peer);
    let id = send(&run, "first");
    let said = at_of(&run, &eid(&id, ""));
    assert!(heard(&mut peer, "first"), "{:?}", signalled(&peer.events));
    reactor_reply_from_turn(&mut peer, "one", "answer to first", said + 0.001);
    wait_reply(&run, &id, 30);
    let before = read(&run, "Vm:kitchen", "unprocessed");
    send(&run, "third");
    let ok = heard(&mut peer, "third");
    assert!(ok, "a message after an answered one is signalled: signals {:?}; unprocessed before {before}, after {}", signalled(&peer.events), read(&run, "Vm:kitchen", "unprocessed"));
}

use graphlink_shm::cells::{Cell, CellsReader};
fn seat_cells(name: &str) -> CellsReader {
    let end = Instant::now() + Duration::from_secs(60);
    loop { match CellsReader::attach(format!("/gl-{name}-sc")) { Ok(r) => return r, Err(e) => { assert!(Instant::now() < end, "no cell table: {e}"); std::thread::sleep(Duration::from_millis(50)); } } }
}
/// the peer subscribes its own `Vm:kitchen.unprocessed` the way the reactor does: a prefix with the one prop; the seat publishes the CURRENT value into a cell the peer reads
fn sub_unprocessed(peer: &mut PeerEnd) { say(peer, vec![Op::Sub { target: graphlink_core::frame::Target::Prefix("Vm:kitchen".into()), props: Some(vec!["unprocessed".into()]), limit: None }]); }
/// the text of the `unprocessed` value in the peer's replica ("-" for null or no cell yet)
fn replica_text(r: &CellsReader) -> String {
    let c: Option<Cell> = r.get("Vm:kitchen\u{1}unprocessed", 1_000_000, 32).unwrap();
    c.and_then(|c| c.value["text"].as_str().map(String::from)).unwrap_or_else(|| "-".into())
}
fn unprocessed_is_null(run: &Run) -> bool { read(run, "Vm:kitchen", "unprocessed").starts_with("null") }
fn replica_becomes(r: &CellsReader, text: &str, secs: u64) -> bool {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end { if replica_text(r) == text { return true; } std::thread::sleep(Duration::from_millis(100)); }
    false
}

#[test]
fn the_seat_publishes_the_unprocessed_value_to_a_peer_that_subscribed_it_and_keeps_it_current() {
    let (run, n, mut peer) = seat_with_grants("ms-val", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let cells = seat_cells(&n.0);
    sub_unprocessed(&mut peer);
    send(&run, "first");
    assert!(replica_becomes(&cells, "first", 60), "the replica shows the message once it arrives: {}", replica_text(&cells));
    send(&run, "second");
    assert!(replica_becomes(&cells, "second", 60), "and the next one, while the first is unanswered: {}", replica_text(&cells));
}

#[test]
fn the_replica_keeps_the_answered_message_and_shows_the_next_one_after_it() {
    let (run, n, mut peer) = seat_with_grants("ms-val2", Some(json!(["*"])), &brain_facts("kitchen"));
    link_up(&run);
    let cells = seat_cells(&n.0);
    sub_unprocessed(&mut peer);
    let id = send(&run, "first");
    let said = at_of(&run, &eid(&id, ""));
    assert!(replica_becomes(&cells, "first", 60), "{}", replica_text(&cells));
    reactor_reply_from_turn(&mut peer, "one", "answer to first", said + 0.001);
    wait_reply(&run, &id, 30);
    // a null is NOT published: the replica keeps the last message (the reactor keeps its own set of answered messages, so it does not answer it twice)
    assert!(unprocessed_is_null(&run), "the seat's value is null once answered");
    send(&run, "third");
    assert!(replica_becomes(&cells, "third", 60), "a message after an answered one shows: {}", replica_text(&cells));
}

/// the REAL petri peer (the binary Memo runs; `PETRI_BIN` names it, the test is skipped without it) against a throwaway seat that declares it as Memo does:
/// a funclet written to `petri::Dish:main.funclet`, a person's message, and the recall the funclet made comes back as `membrane::PetriRecall:main.text`
fn put(run: &Run, eid: &str, prop: &str, v: J) {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "entity_write", "arguments": {"spec": eid, "prop": prop, "value": v}}}).to_string();
    let _ = authed(run, "POST", "/mcp", &body);
}
struct Kill(Child);
impl Drop for Kill { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }
#[test]
fn the_real_petri_peer_turns_a_persons_message_into_a_recall_through_a_funclet_written_to_its_dish() {
    let Ok(bin) = std::env::var("PETRI_BIN") else { eprintln!("skipped: PETRI_BIN names the graphlink-petri binary"); return };
    let name = peer_name();
    let _names = Names(name.clone());
    let decl_p = json!([{"name": name, "ns": "petri", "ring_bytes": 65536, "slots": 2048, "key_cap": 128, "val_cap": 65536, "spins": 1_000_000, "depth": 32}]).to_string();
    let mut facts = vec![format!("peers={decl_p}")];
    facts.extend(brain_facts("react"));
    let run = start_ex(&tmp("petri-real"), &facts, &[]);
    let token = graphlink_auth::mint_with(&secret(&run.dir), "peer:petri", "P", &[("ns", json!("petri")), ("grants", json!(["membrane::PetriRecall:"]))], 600.0, now()).unwrap();
    let tf = run.dir.join("petri.token"); std::fs::write(&tf, &token).unwrap();
    let child = Command::new(&bin).args(["serve", "--peer", &name, "--ns", "petri", "--seed", "1", "--recall-lines", "20", "--slots", "2048", "--key-cap", "128", "--val-cap", "65536", "--epoch", "1", "--spins", "1000000", "--depth", "32", "--nap-ms", "200", "--die-with-parent", "--token-file", tf.to_str().unwrap()])
        .stderr(std::fs::File::create(run.dir.join("petri.err")).unwrap()).spawn().unwrap();
    let _kill = Kill(child);
    assert!(wait_for(&run, "Vm:petri", "link", "up", 60).contains("up"), "the real petri peer's link comes up: {}", std::fs::read_to_string(run.dir.join("petri.err")).unwrap_or_default());
    put(&run, "petri::Dish:main", "funclet", json!({"id": "probe-1", "patterns": [{"name": "m", "fields": ["text"]}], "lines": ["m.topic = 'greeting'", "m.heard = 1", "this"], "copies": 1}));
    send(&run, "hello Brenna");
    let got = wait_for(&run, "membrane::PetriRecall:main", "text", "topic: greeting", 60);
    assert!(got.contains("topic: greeting") && got.contains("heard: 1"), "the recall the funclet made: {got:?}; peer log: {}", std::fs::read_to_string(run.dir.join("petri.err")).unwrap_or_default());
}

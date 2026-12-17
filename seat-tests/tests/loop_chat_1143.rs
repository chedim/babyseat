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

// ---- the clifflet runner for peers -----------------------------------------------------------------------------------------------------------------------

#[test]
fn a_peer_writes_code_and_gets_the_value_back_on_the_same_node() {
    let (run, _n, mut peer) = seat_with_grants("lc-cliff", Some(json!(["*"])), &[]);
    assert_eq!(ask(&mut peer, "membrane::Cliff:kitchen:one", "code", json!("1 + 2 * 3")), None);
    assert!(wait_for(&run, "membrane::Cliff:kitchen:one", "result", "7", 60).contains('7'), "{}", read(&run, "membrane::Cliff:kitchen:one", "error"));
    assert!(read(&run, "membrane::Cliff:kitchen:one", "error").starts_with("null"), "a value has no error");
}

#[test]
fn a_program_whose_value_is_text_speaks_the_reply_into_the_chat() {
    // THE REPLY IS THE PROGRAM'S VALUE (docs/messenger.md): a program whose value is a non-empty TEXT IS the mind's reply, and the seat builds the message from it HERE, in the same round.
    let (run, _n, mut peer) = seat_with_grants("lc-say", Some(json!(["*"])), &[]);
    assert_eq!(ask(&mut peer, "membrane::Cliff:kitchen:say", "code", json!("'hi there'")), None);
    let last = wait_for(&run, "membrane::Chat:main", "last", "say", 60);
    assert!(last.contains("-rsay"), "the value built a message (its id carries the node's suffix) and made it the chat's last: {last}");
    let rid = read(&run, "membrane::Chat:main", "last").rsplit(':').next().unwrap().to_string();
    assert_eq!(read(&run, &eid(&rid, ""), "text"), "hi there", "the message's text IS the program's value");
    assert_eq!(read(&run, &eid(&rid, ""), "sent_by"), "reactor", "the seat is the sender");
    assert!(read(&run, &eid(&rid, ""), "body").len() > 0, "it carries its SemText body like any message");
}

#[test]
fn a_reply_msg_writes_the_value_onto_the_lane_message_not_a_chat_message() {
    // A reactor LANE node carries `reply_msg` (the lane message eid): the program's value is written onto that message's `.reply`, and no chat message is built.
    let (run, _n, mut peer) = seat_with_grants("lc-rmsg", Some(json!(["*"])), &[]);
    let lane = "membrane::Chat:goal-x:message:m1";
    assert_eq!(ask(&mut peer, "membrane::Cliff:kitchen:r1", "reply_msg", json!(lane)), None);
    assert_eq!(ask(&mut peer, "membrane::Cliff:kitchen:r1", "code", json!("'DONE: ok'")), None);
    let reply = wait_for(&run, lane, "reply", "DONE", 60);
    assert!(reply.contains("DONE: ok"), "the value landed on the lane message's reply: {reply}");
    assert!(!read(&run, "membrane::Chat:main", "last").contains("-rr1"), "and NO chat message was built for it: {}", read(&run, "membrane::Chat:main", "last"));
}

#[test]
fn a_reply_chat_targets_the_lane_chat_and_never_main() {
    // A reactor LANE answers into its own chat (`Cliff.reply_chat`), not the main chat: goalgraph collects the planner/worker reply there.
    let (run, _n, mut peer) = seat_with_grants("lc-lane", Some(json!(["*"])), &[]);
    assert_eq!(ask(&mut peer, "membrane::Cliff:kitchen:lane", "reply_chat", json!("goal-x")), None);
    assert_eq!(ask(&mut peer, "membrane::Cliff:kitchen:lane", "code", json!("'hello lane'")), None);
    let last = wait_for(&run, "membrane::Chat:goal-x", "last", "lane", 60);
    assert!(last.contains("-rlane"), "the value built the reply in the target chat: {last}");
    assert!(!read(&run, "membrane::Chat:main", "last").contains("-rlane"), "and NOT in the main chat");
}

#[test]
fn a_program_whose_value_is_not_text_does_not_speak() {
    let (run, _n, mut peer) = seat_with_grants("lc-nosay", Some(json!(["*"])), &[]);
    assert_eq!(ask(&mut peer, "membrane::Cliff:kitchen:num", "code", json!("1 + 2")), None);
    assert!(wait_for(&run, "membrane::Cliff:kitchen:num", "result", "3", 60).contains('3'));
    std::thread::sleep(Duration::from_millis(300));
    let last = read(&run, "membrane::Chat:main", "last");
    assert!(last.starts_with("null") || !last.contains("num"), "a number value is not a reply: {last}");
}

#[test]
fn a_block_that_fails_writes_error_text_not_a_result() {
    let (run, _n, mut peer) = seat_with_grants("lc-cliff-err", Some(json!(["*"])), &[]);
    assert_eq!(ask(&mut peer, "membrane::Cliff:kitchen:bad", "code", json!("this is not a block ((")), None);
    let e = wait_for(&run, "membrane::Cliff:kitchen:bad", "error", "Error:", 60);
    assert!(e.starts_with("Error: ") && e.contains("eval"), "{e}");
    assert!(read(&run, "membrane::Cliff:kitchen:bad", "result").starts_with("null"));
}

#[test]
fn code_on_a_node_of_a_namespace_that_is_no_peer_up_is_not_run() {
    let (run, _n, _peer) = seat_with_grants("lc-cliff-nopeer", Some(json!(["*"])), &[]);
    // a person's write (the door) of a Cliff node that names no connected peer: the runner is for peers only
    put(&run, "membrane::Cliff:nobody:one", "code", json!("1 + 1"));
    std::thread::sleep(Duration::from_secs(4));
    assert!(read(&run, "membrane::Cliff:nobody:one", "result").starts_with("null"), "{}", read(&run, "membrane::Cliff:nobody:one", "result"));
}

// ---- a refused node ANSWERS (a peer must never wait on a silence) ---------------------------------------------------------------------------------------

#[test]
fn a_bad_id_answers_error_in_plain_words() {
    let (run, _n, mut peer) = seat_with_grants("lc-cliff-id", Some(json!(["*"])), &[]);
    assert_eq!(ask(&mut peer, "membrane::Cliff:kitchen:call_2_2_0", "code", json!("1 + 1")), None);
    let e = wait_for(&run, "membrane::Cliff:kitchen:call_2_2_0", "error", "refused", 60);
    assert!(e.contains("refused") && e.contains("letters and digits"), "{e}");
    assert!(read(&run, "membrane::Cliff:kitchen:call_2_2_0", "result").starts_with("null"), "a refused block has no result");
}

#[test]
fn a_namespace_that_is_not_a_connected_peer_answers_error() {
    let (run, _n, _peer) = seat_with_grants("lc-cliff-ns", Some(json!(["*"])), &[]);
    put(&run, "membrane::Cliff:nobody:one", "code", json!("1 + 1"));
    let e = wait_for(&run, "membrane::Cliff:nobody:one", "error", "refused", 60);
    assert!(e.contains("refused") && e.contains("nobody") && e.contains("not a connected peer"), "{e}");
}

#[test]
fn empty_code_answers_error() {
    let (run, _n, mut peer) = seat_with_grants("lc-cliff-empty", Some(json!(["*"])), &[]);
    assert_eq!(ask(&mut peer, "membrane::Cliff:kitchen:e1", "code", json!("  ")), None);
    let e = wait_for(&run, "membrane::Cliff:kitchen:e1", "error", "refused", 60);
    assert!(e.contains("code is empty"), "{e}");
}

// ---- the brain resolves a turn without answering: an explicit write ---------------------------------------------------------------------------------------

// ---- the tool rows of a RUNNING brain turn are on the page as they are issued ------------------------------------------------------------------------------

fn tools_names(v: &J) -> Vec<String> { v["tools"].as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default() }
fn rows(v: &J) -> Vec<(String, String, J)> { v["tool_calls"].as_array().map(|a| a.iter().map(|r| (r["name"].as_str().unwrap_or("").to_string(), r["input"].to_string(), r["result"].clone())).collect()).unwrap_or_default() }
fn until_tools(run: &Run, id: &str, n: usize, secs: u64) -> J {
    let end = Instant::now() + Duration::from_secs(secs);
    loop { let v = view(run, id); if tools_names(&v).len() >= n || Instant::now() > end { return v; } std::thread::sleep(Duration::from_millis(100)); }
}

// ---- the seat WRITES to a peer's entity: a write to an id of another namespace goes to its owner over the link (`wr`), and the owner's verdict (`res`) comes back to the writer ---------------------------------
const WRITER_PACK: &str = "PACK outw 1\nBox.k getter: 1\nBox.go on-setter outw:\n  ALWAYS:\n    ('kitchen::Lamp:desk').power = 'on'\n";
fn wr_seen(peer: &mut PeerEnd) -> Option<(String, String, String, J)> {
    peer.events.iter().find_map(|e| if let Event::Op(Op::Wr { wid, id, prop, value }) = e { Some((wid.clone(), id.clone(), prop.clone(), value.clone())) } else { None })
}
fn read_prop(run: &Run, eid: &str, prop: &str) -> String {
    let token = std::fs::read_to_string(run.dir.join("admin.token")).unwrap();
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "run_cliff", "arguments": {"code": format!("${{'{eid}'}}['{prop}']")}}}).to_string();
    let mut s = TcpStream::connect(("127.0.0.1", run.port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    s.write_all(format!("POST /mcp HTTP/1.1\r\nHost: t\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", token.trim(), body.len()).as_bytes()).unwrap();
    let mut out = vec![]; let _ = s.read_to_end(&mut out);
    String::from_utf8_lossy(&out).to_string()
}

#[test]
fn a_write_to_a_peers_entity_reaches_the_peer_and_its_refusal_comes_back_to_the_writer() {
    let (run, _n, mut peer) = seat_with_grants("lc-wr-out", Some(json!(["*"])), &[]);
    link_up(&run);
    put(&run, "Pack:outw", "text", json!(WRITER_PACK));
    put(&run, "Box:a", "go", json!(1));
    assert!(peer.until(30_000, |ev| wr_seen_in(ev).is_some()), "the write never reached the peer: {:?}", peer.events);
    let (wid, id, prop, value) = wr_seen(&mut peer).unwrap();
    assert_eq!((id.as_str(), prop.as_str(), &value), ("kitchen::Lamp:desk", "power", &json!("on")), "the write as the owner spells it");
    say(&mut peer, vec![Op::Res { wid, refused: Some("no such lamp".into()) }]);
    let end = Instant::now() + Duration::from_secs(30);
    let mut got = String::new();
    while Instant::now() < end { got = read_prop(&run, "Box:a", "refused"); if got.contains("no such lamp") { break; } std::thread::sleep(Duration::from_millis(150)); }
    assert!(got.contains("refused") && got.contains("no such lamp"), "the peer's refusal is the writer's, as any refused write: {got}");
}

#[test]
fn a_write_the_peer_accepts_leaves_the_writer_alone_and_a_namespace_nobody_owns_is_refused_at_once() {
    let (run, _n, mut peer) = seat_with_grants("lc-wr-ok", Some(json!(["*"])), &[]);
    link_up(&run);
    put(&run, "Pack:outw", "text", json!(WRITER_PACK));
    put(&run, "Box:a", "go", json!(1));
    assert!(peer.until(30_000, |ev| wr_seen_in(ev).is_some()), "the write never reached the peer");
    let (wid, ..) = wr_seen(&mut peer).unwrap();
    say(&mut peer, vec![Op::Res { wid, refused: None }]);
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!read_prop(&run, "Box:a", "refused").contains("refused: "), "accepted: nothing is said to the writer: {}", read_prop(&run, "Box:a", "refused"));
    put(&run, "Pack:nobodyw", "text", json!("PACK nobodyw 1\nCrate.k getter: 1\nCrate.go on-setter nobodyw:\n  ALWAYS:\n    ('nobody::X:y').p = 1\n"));
    put(&run, "Crate:a", "go", json!(1));
    let end = Instant::now() + Duration::from_secs(20);
    let mut got = String::new();
    while Instant::now() < end { got = read_prop(&run, "Crate:a", "refused"); if got.contains("nobody is not connected") { break; } std::thread::sleep(Duration::from_millis(150)); }
    assert!(got.contains("nobody is not connected"), "refused in the round of the write: {got}");
}

#[test]
fn a_direct_write_to_a_peers_entity_reaches_the_peer_too() {
    // Memo's smoke test wrote `petri::Dish:main.funclet` with entity_write and got a bare null: no Dish ever appeared (2026-12-16)
    let (run, _n, mut peer) = seat_with_grants("lc-wr-direct", Some(json!(["*"])), &[]);
    link_up(&run);
    put(&run, "kitchen::Dish:main", "funclet", json!({"id": "probe-1", "patterns": [], "lines": ["this"], "copies": 1}));
    assert!(peer.until(30_000, |ev| wr_seen_in(ev).is_some()), "a direct write never reached the peer: {:?}", peer.events);
    let (_, id, prop, value) = wr_seen(&mut peer).unwrap();
    assert_eq!((id.as_str(), prop.as_str()), ("kitchen::Dish:main", "funclet"));
    assert_eq!(value["id"], "probe-1");
}
fn wr_seen_in(ev: &[Event]) -> Option<()> { ev.iter().find_map(|e| if let Event::Op(Op::Wr { .. }) = e { Some(()) } else { None }) }

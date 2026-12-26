//! The seat's local peers over shared memory (docs/graph-link.md, section 18). The seat is started with the fact `peers`; for each declared peer it makes the control rings and
//! no cell table (protocol v2 is events); the peer (the test, using graphlink-shm and graphlink-core as any other program would) attaches, opens a link with a `hello`, and the seat shows it as `Vm:<ns>`.
#![cfg(all(feature = "bin", unix))]
mod common;

use graphlink_core::frame::{Frame, Op, V2};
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
struct Run { child: Child, _lines: Receiver<String>, port: u16 }
impl Drop for Run { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn tmp(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("cliffvm-peers-{tag}-{}-{}", std::process::id(), common::unique()));
    std::fs::create_dir_all(&d).unwrap();
    d
}
/// a peer name short enough for a region name (the longest region name is 31 bytes: `/gl-<name>-ctl`)
fn peer_name() -> String { format!("t{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap()) }

/// removes the region names of a peer when the test ends: the seat is killed, not stopped, so nobody else would
struct Names(String);
impl Drop for Names { fn drop(&mut self) { let _ = graphlink_shm::remove_region(&format!("/gl-{}-ctl", self.0)); } }

fn command(dir: &std::path::Path, facts: &[String]) -> Command { command_with(dir, facts, &[]) }
fn command_with(dir: &std::path::Path, facts: &[String], extra: &[std::path::PathBuf]) -> Command {
    let r = repo();
    let list = std::fs::read_to_string(r.join("membrane/apps/barest.packs")).unwrap();
    let mut packs: Vec<String> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(|n| r.join(format!("membrane/packs/{n}.c1f")).to_string_lossy().to_string()).collect();
    packs.extend(extra.iter().map(|p| p.to_string_lossy().to_string()));
    let mut cmd = Command::new(cliffvm_bin());
    cmd.current_dir(dir).arg("run").args(packs).arg(r.join("membrane/apps/barest.c1f")).args(["--store", dir.join("seat.sqlite").to_str().unwrap(), "--port", "0"]);
    for f in facts { cmd.arg("--fact").arg(f); }
    cmd
}
fn start(dir: &std::path::Path, facts: &[String]) -> Run { start_with(dir, facts, &[]) }
fn start_with(dir: &std::path::Path, facts: &[String], extra: &[std::path::PathBuf]) -> Run {
    let mut child = command_with(dir, facts, extra).stdout(Stdio::piped()).stderr(std::fs::File::create(dir.join("err.log")).unwrap()).spawn().unwrap();
    let out = child.stdout.take().unwrap();
    let (tx, rx) = channel();
    std::thread::spawn(move || for l in BufReader::new(out).lines().map_while(Result::ok) { if tx.send(l).is_err() { break; } });
    let line = rx.recv_timeout(Duration::from_secs(120)).unwrap_or_else(|_| panic!("the door came up: {}", std::fs::read_to_string(dir.join("err.log")).unwrap_or_default()));
    let port: u16 = line.rsplit(':').next().unwrap().trim().parse().unwrap();
    Run { child, _lines: rx, port }
}
fn http(port: u16, method: &str, path: &str, body: &str) -> (u16, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    s.write_all(format!("{method} {path} HTTP/1.1\r\nHost: t\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).unwrap();
    let mut out = vec![]; let _ = s.read_to_end(&mut out);
    let text = String::from_utf8_lossy(&out).to_string();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    (head.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0), body.to_string())
}
fn call(port: u16, tool: &str, args: J) -> String {
    let (st, body) = http(port, "POST", "/mcp", &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": args}}).to_string());
    assert_eq!(st, 200, "{body}");
    let r: J = serde_json::from_str(&body).unwrap();
    r["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{r}")).to_string()
}
fn read(port: u16, spec: &str, prop: &str) -> String { call(port, "run_cliff", json!({"code": format!("${{'{}'}}['{}']", spec, prop)})) }

fn decl(name: &str) -> String { json!([{"name": name, "ring_bytes": 65536, "v2": {"queue_bytes": 1048576, "window": 64, "reassembly_bytes": 1048576, "stall_s": 60}}]).to_string() }

fn wait_for(port: u16, spec: &str, prop: &str, want: &str, secs: u64) -> String {
    let end = Instant::now() + Duration::from_secs(secs);
    loop {
        let v = read(port, spec, prop);
        if v.contains(want) || Instant::now() > end { return v; }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// the peer's end of the control rings: attach (the seat makes them at start), and run a Link over them
struct PeerEnd { ctl: Shm, link: Link, events: Vec<Event> }
impl PeerEnd {
    fn attach(name: &str, ns: &str) -> PeerEnd {
        let end = Instant::now() + Duration::from_secs(60);
        let ctl = loop { match Shm::attach(format!("/gl-{name}-ctl")) { Ok(s) => break s, Err(e) => { assert!(Instant::now() < end, "the seat never made its control rings: {e}"); std::thread::sleep(Duration::from_millis(50)); } } };
        let mut p = PeerEnd { ctl, link: Link::new(Me { ns: ns.into(), build: "test-peer".into(), epoch: 1.0, support: vec![V2], initiator: false }), events: vec![] };
        let hello = p.link.open();
        p.ctl.send(&hello).unwrap();
        p
    }
    fn until(&mut self, ms: u64, done: impl Fn(&[Event]) -> bool) -> bool {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            while let Some(f) = self.ctl.recv().unwrap() {
                let f: Frame = f;
                let (ev, reply) = self.link.receive(f);
                self.events.extend(ev);
                if let Some(r) = reply { self.ctl.send(&r).unwrap(); }
            }
            if self.link.is_open() && self.link.ack_due() { if let Ok(f) = self.link.ack_frame() { self.ctl.send(&f).unwrap(); } }
            if done(&self.events) { return true; }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }
}

#[test]
fn a_declared_peer_opens_a_link_over_shared_memory_and_the_seat_shows_it_as_a_vm() {
    let name = peer_name();
    let _names = Names(name.clone());
    let run = start(&tmp("open"), &[format!("peers={}", decl(&name))]);
    let mut peer = PeerEnd::attach(&name, "kitchen");
    assert!(peer.until(30_000, |ev| ev.iter().any(|e| matches!(e, Event::Opened { .. }))), "the seat's hello never came: {:?}", peer.events);
    let opened = peer.events.iter().find_map(|e| if let Event::Opened { peer_ns, version, .. } = e { Some((peer_ns.clone(), *version)) } else { None }).unwrap();
    assert_eq!(opened, ("membrane".to_string(), 2), "the seat says who it is: its namespace, and the version agreed (protocol v2: events)");
    // the seat has taken the peer's hello: the peer is a Vm of kind peer, connected
    assert!(wait_for(run.port, "Vm:kitchen", "state", "connected", 30).contains("connected"), "the Vm of the peer: {}", read(run.port, "Vm:kitchen", "state"));
    assert!(read(run.port, "Vm:kitchen", "kind").contains("peer"));
    assert!(read(run.port, "Vm:kitchen", "link").contains("up"));
}

#[test]
fn a_peer_that_goes_away_is_shown_as_gone_not_deleted() {
    let name = peer_name();
    let _names = Names(name.clone());
    let run = start(&tmp("gone"), &[format!("peers={}", decl(&name))]);
    let mut peer = PeerEnd::attach(&name, "garage");
    assert!(peer.until(30_000, |ev| ev.iter().any(|e| matches!(e, Event::Opened { .. }))));
    assert!(wait_for(run.port, "Vm:garage", "state", "connected", 30).contains("connected"));
    drop(peer);
    assert!(wait_for(run.port, "Vm:garage", "state", "gone", 30).contains("gone"), "{}", read(run.port, "Vm:garage", "state"));
    assert!(read(run.port, "Vm:garage", "link").contains("gone"), "the entity is still there");
}

#[test]
fn a_page_is_still_a_page_a_vm_without_a_link_keeps_kind_page() {
    let run = start(&tmp("page"), &[]);
    // a Vm written the way a page does it (caps), no peer involved
    call(run.port, "entity_write", json!({"spec": "Vm:p00000001", "prop": "caps", "value": {"protocol": 1}}));
    assert!(read(run.port, "Vm:p00000001", "kind").contains("page"));
}

#[test]
fn a_declaration_the_seat_cannot_use_stops_the_start_and_names_the_fact() {
    for (bad, why) in [
        (json!([{"name": "x".repeat(40), "ring_bytes": 4096, "v2": {"queue_bytes": 1024, "window": 8, "reassembly_bytes": 1024, "stall_s": 5}}]).to_string(), "name"),
        (json!([{"name": "ok", "v2": {"queue_bytes": 1024, "window": 8, "reassembly_bytes": 1024, "stall_s": 5}}]).to_string(), "ring_bytes"),
        (json!([{"name": "ok", "ring_bytes": 4096}]).to_string(), "v2"),
        (json!([{"name": "ok", "ring_bytes": 4096, "v2": {"queue_bytes": 0, "window": 8, "reassembly_bytes": 1024, "stall_s": 5}}]).to_string(), "queue_bytes"),
        (json!([{"name": "ok", "ring_bytes": 4096, "v2": {"queue_bytes": 1024, "window": 8, "reassembly_bytes": 1024}}]).to_string(), "stall_s"),
        (json!({"name": "not a list"}).to_string(), "list"),
    ] {
        let dir = tmp("bad");
        let out = command(&dir, &[format!("peers={bad}")]).stdout(Stdio::null()).stderr(Stdio::piped()).output().unwrap();
        assert!(!out.status.success(), "{bad}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("peers") && err.contains(why), "{bad}: {err}");
    }
}

#[test]
fn a_seat_that_died_leaves_stale_region_names_and_the_next_start_clears_its_own() {
    let name = peer_name();
    let _names = Names(name.clone());
    // the names a dead seat would have left: made and never dropped
    std::mem::forget(Shm::create(format!("/gl-{name}-ctl"), 4096).unwrap());
    let run = start(&tmp("stale"), &[format!("peers={}", decl(&name))]);
    let mut peer = PeerEnd::attach(&name, "kitchen");
    assert!(peer.until(30_000, |ev| ev.iter().any(|e| matches!(e, Event::Opened { .. }))), "the seat could not use its own names: {}", std::fs::read_to_string(std::env::temp_dir()).unwrap_or_default());
    drop(run);
}

fn put(port: u16, eid: &str, prop: &str, v: J) { call(port, "entity_write", json!({"spec": eid, "prop": prop, "value": v})); }

impl PeerEnd {
    fn say(&mut self, ops: Vec<Op>) { let f = self.link.send(ops).expect("the link is open"); self.ctl.send(&f).unwrap(); }
    fn open(name: &str, ns: &str) -> PeerEnd {
        let mut p = PeerEnd::attach(name, ns);
        assert!(p.until(30_000, |ev| ev.iter().any(|e| matches!(e, Event::Opened { .. }))), "the link never opened");
        p
    }
}
// ---- forwarded writes: a peer asks the seat to write one of ITS nodes; a c1f policy (the fact `peer_writes`) decides, and the default is no ------------------------------------------------

fn wr(wid: &str, id: &str, prop: &str, value: J) -> Op { Op::Wr { wid: wid.into(), id: id.into(), prop: prop.into(), value } }
/// the receipt the peer gets for a write: None until it comes
fn receipt(ev: &[Event], wid: &str) -> Option<Option<String>> {
    ev.iter().find_map(|e| if let Event::Op(Op::Res { wid: w, refused }) = e { if w == wid { Some(refused.clone()) } else { None } } else { None })
}
fn rule_fact() -> String { format!("peer_writes={}", json!([{"peer": "kitchen", "prefix": "Lamp:"}])) }

#[test]
fn a_write_a_peer_asks_for_is_refused_by_default_with_the_reason_and_changes_nothing() {
    let name = peer_name();
    let _names = Names(name.clone());
    let run = start(&tmp("wr-no"), &[format!("peers={}", decl(&name))]);
    put(run.port, "Lamp:desk", "power", json!("off"));
    let mut peer = PeerEnd::open(&name, "kitchen");
    peer.say(vec![wr("w1", "Lamp:desk", "power", json!("on"))]);
    assert!(peer.until(30_000, |ev| receipt(ev, "w1").is_some()), "no receipt came: {:?}", peer.events);
    let why = receipt(&peer.events, "w1").unwrap().expect("refused");
    assert!(why.contains("peer_writes"), "the reason names the fact that decides: {why}");
    assert!(read(run.port, "Lamp:desk", "power").contains("off"), "nothing was written");
}

#[test]
fn a_rule_in_the_fact_lets_a_peer_write_the_nodes_it_names_and_only_those() {
    let name = peer_name();
    let _names = Names(name.clone());
    let run = start(&tmp("wr-yes"), &[format!("peers={}", decl(&name)), rule_fact()]);
    put(run.port, "Lamp:desk", "power", json!("off"));
    put(run.port, "Door:front", "locked", json!(true));
    let mut peer = PeerEnd::open(&name, "kitchen");
    peer.say(vec![wr("w1", "Lamp:desk", "power", json!("on")), wr("w2", "Door:front", "locked", json!(false))]);
    assert!(peer.until(30_000, |ev| receipt(ev, "w1").is_some() && receipt(ev, "w2").is_some()), "{:?}", peer.events);
    assert_eq!(receipt(&peer.events, "w1").unwrap(), None, "accepted: ok");
    assert!(receipt(&peer.events, "w2").unwrap().is_some(), "outside the prefix: refused");
    assert!(wait_for(run.port, "Lamp:desk", "power", "on", 30).contains("on"));
    let door = read(run.port, "Door:front", "locked");
    assert!(door.to_lowercase().contains("true") && !door.to_lowercase().contains("false"), "the door was not touched: {door}");
}

#[test]
fn a_rule_is_for_one_peer_another_peer_is_refused_by_it() {
    let name = peer_name();
    let _names = Names(name.clone());
    let run = start(&tmp("wr-other"), &[format!("peers={}", decl(&name)), rule_fact()]);
    put(run.port, "Lamp:desk", "power", json!("off"));
    let mut peer = PeerEnd::open(&name, "garage");   // the rule names `kitchen`
    peer.say(vec![wr("w1", "Lamp:desk", "power", json!("on"))]);
    assert!(peer.until(30_000, |ev| receipt(ev, "w1").is_some()));
    assert!(receipt(&peer.events, "w1").unwrap().is_some());
    assert!(read(run.port, "Lamp:desk", "power").contains("off"));
}

#[test]
fn a_peer_cannot_ask_the_seat_to_write_a_node_of_another_namespace() {
    let name = peer_name();
    let _names = Names(name.clone());
    let run = start(&tmp("wr-ns"), &[format!("peers={}", decl(&name)), format!("peer_writes={}", json!([{"peer": "kitchen", "prefix": ""}]))]);   // a rule that allows everything it can
    let mut peer = PeerEnd::open(&name, "kitchen");
    peer.say(vec![wr("w1", "garage::Lamp:1", "power", json!("on"))]);
    assert!(peer.until(30_000, |ev| receipt(ev, "w1").is_some()));
    let why = receipt(&peer.events, "w1").unwrap().expect("refused");
    assert!(why.contains("not a node of this seat"), "{why}");
    drop(run);
}



#[test]
fn the_seat_lists_the_peers_that_are_connected_and_a_peer_that_goes_away_leaves_the_list() {
    // `Peers:seat.up` (packs/link.c1f): the namespaces of the peers whose link is up; a log tab follows it, so a tab comes and goes with its peer
    let name = peer_name();
    let _names = Names(name.clone());
    let run = start(&tmp("peers-up"), &[format!("peers={}", decl(&name))]);
    assert!(!read(run.port, "Peers:seat", "up").contains("kitchen"), "nobody is connected yet");
    let peer = PeerEnd::open(&name, "kitchen");
    assert!(wait_for(run.port, "Peers:seat", "up", "kitchen", 30).contains("kitchen"), "a connected peer is not in the list");
    drop(peer);
    let end = Instant::now() + Duration::from_secs(30);
    while read(run.port, "Peers:seat", "up").contains("kitchen") && Instant::now() < end { std::thread::sleep(Duration::from_millis(300)); }
    assert!(!read(run.port, "Peers:seat", "up").contains("kitchen"), "a peer that went away is still in the list: {}", read(run.port, "Peers:seat", "up"));
}

/// A write is ONE call for every entity: when it returns, the owner has taken it (operator 2026-12-23).
#[test]
fn a_write_to_a_peers_entity_returns_when_the_peer_has_taken_it() {
    let name = peer_name();
    let _names = Names(name.clone());
    let run = start_with(&tmp("atomic-write2"), &[format!("peers={}", decl(&name))], &[]);
    let mut peer = PeerEnd::open(&name, "kitchen");
    assert!(wait_for(run.port, "Vm:kitchen", "link", "up", 30).contains("up"), "the link is up before the write");
    let port = run.port;
    let writer = std::thread::spawn(move || { let out = call(port, "entity_write", json!({"spec": "kitchen::Lamp:desk", "prop": "power", "value": "on"})); (Instant::now(), out) });
    assert!(peer.until(30_000, |ev| ev.iter().any(|e| matches!(e, Event::Op(Op::Wr { .. })))), "the write never reached the peer: {:?}", peer.events);
    std::thread::sleep(Duration::from_millis(2000));
    let wid = peer.events.iter().find_map(|e| if let Event::Op(Op::Wr { wid, .. }) = e { Some(wid.clone()) } else { None }).unwrap();
    let answered = Instant::now();
    peer.say(vec![Op::Res { wid, refused: None }]);
    let (returned, out) = writer.join().unwrap();
    assert!(returned >= answered, "the call returned before the peer had taken the write");
    assert!(out.contains("wrote kitchen::Lamp:desk.power"), "{out}");
}

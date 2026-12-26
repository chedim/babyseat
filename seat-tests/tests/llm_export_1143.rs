//! The model link on the shipped packs (docs/reactor.md, "The model link needs the export"; docs/graph-link.md).
#![cfg(all(feature = "bin", unix))]
mod common;

use graphlink_core::frame::{Frame, V2};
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


fn put(port: u16, eid: &str, prop: &str, v: J) { call(port, "entity_write", json!({"spec": eid, "prop": prop, "value": v})); }
impl PeerEnd {
    fn open(name: &str, ns: &str) -> PeerEnd {
        let mut p = PeerEnd::attach(name, ns);
        assert!(p.until(30_000, |ev| ev.iter().any(|e| matches!(e, Event::Opened { .. }))), "the link never opened");
        p
    }
}
use graphlink_core::coalesce::{Owner, OwnerLimits, State};
use graphlink_core::frame::{Op as Op2};
use graphlink_core::replica::{Replica, ReaderLimits};
use serde_json::Map;

/// what the fake model peer owns: its reply nodes
#[derive(Default)]
struct Mine(std::collections::BTreeMap<String, (f64, Map<String, J>)>);
impl State for Mine {
    fn entity(&self, eid: &str) -> Option<(f64, Map<String, J>)> { self.0.get(eid).cloned() }
    fn is_exported(&self, eid: &str) -> bool { self.0.contains_key(eid) }
    fn exported_ids(&self) -> Vec<String> { self.0.keys().cloned().collect() }
}
fn obj(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }

/// The model link, end to end, on the SHIPPED packs: a connector peer (the test plays `graphlink-claude`) sees the seat's `LlmRequest` and its `LlmMsg` in its replica, and
/// nothing else of the seat; its reply nodes come back and the seat keeps ONE answer on the request.
#[test]
fn a_model_peer_sees_the_request_and_only_the_model_call_and_its_reply_comes_back_as_the_answer() {
    let name = peer_name();
    let _names = Names(name.clone());
    let run = start(&tmp("llm-export"), &[format!("peers={}", json!([{"name": name, "ns": "tester", "ring_bytes": 65536, "v2": {"queue_bytes": 1048576, "window": 64, "reassembly_bytes": 1048576, "stall_s": 60}}]))]);
    let mut peer = PeerEnd::open(&name, "tester");
    assert!(wait_for(run.port, "Vm:tester", "link", "up", 30).contains("up"), "the link is up");
    put(run.port, "membrane::LlmMsg:r1-0:0", "role", json!("user"));
    put(run.port, "membrane::LlmMsg:r1-0:0", "content", json!("hello"));
    put(run.port, "membrane::LlmRequest:r1-0", "server", json!("tester"));
    put(run.port, "membrane::LlmRequest:r1-0", "messages", json!(["membrane::LlmMsg:r1-0:0"]));
    // the peer's replica of the seat
    let mut replica = Replica::new(ReaderLimits { reassembly_bytes: 1 << 20 });
    let end = Instant::now() + Duration::from_secs(30);
    let mut seen = |peer: &mut PeerEnd, replica: &mut Replica| {
        peer.until(200, |_| false);
        for e in std::mem::take(&mut peer.events) { if let Event::Op(op @ (Op2::Val { .. } | Op2::Chunk { .. } | Op2::End { .. })) = e { replica.apply(&op); } }
    };
    while Instant::now() < end && replica.get("membrane::LlmRequest:r1-0").map_or(true, |e| e.props.get("messages").is_none()) { seen(&mut peer, &mut replica); }
    let req = replica.get("membrane::LlmRequest:r1-0").unwrap_or_else(|| panic!("the request never reached the peer: the seat exports no LlmRequest (packs/seat.c1f)"));
    assert_eq!(req.props.get("server"), Some(&json!("tester")));
    assert_eq!(req.props.get("messages"), Some(&json!(["membrane::LlmMsg:r1-0:0"])));
    let msg = replica.get("membrane::LlmMsg:r1-0:0").expect("the message reached the peer");
    assert_eq!(msg.props.get("content"), Some(&json!("hello")));
    // only the model call is shown: the chat, the settings and the rest of the seat are not
    for eid in replica.ids_under("membrane::") { assert!(eid.starts_with("membrane::Llm"), "the seat showed a peer more than the model call: {eid}"); }
    // the peer answers on ITS namespace: the seat reads it (no import, no grant) and keeps one answer
    let mut mine = Mine::default();
    mine.0.insert("tester::Reply:r1-0".into(), (1.0, obj(json!({"state": "done", "chunks": 1, "finish": "stop"}))));
    mine.0.insert("tester::Chunk:r1-0:0".into(), (1.0, obj(json!({"text": "hi there"}))));
    let limits = OwnerLimits { queue_bytes: 1 << 20, window: 64, stall_s: 60.0, frame_limit: peer.ctl.frame_limit() };
    let mut owner = Owner::new(limits, V2, 0.0);
    owner.join(&mine);
    owner.commit(1);
    let t0 = Instant::now();
    for f in owner.pump(&mine, &mut peer.link, peer.ctl.pending_bytes(), t0.elapsed().as_secs_f64()) { peer.ctl.send(&f).unwrap(); }
    let end = Instant::now() + Duration::from_secs(30);
    let mut answer = String::new();
    while Instant::now() < end {
        peer.until(200, |_| false);
        answer = read(run.port, "membrane::LlmRequest:r1-0", "answer");
        if answer.contains("hi there") { break; }
    }
    assert!(answer.contains("hi there") && answer.contains("done"), "the reply of the peer never became the answer: {answer}");
}

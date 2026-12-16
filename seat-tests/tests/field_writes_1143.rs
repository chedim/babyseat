//! The field view's write feed (#1143, operator 2026-12-15: "edges that animate when activated"): `GET /ui/fieldvm/writes?after=<key>&n=<cap>` answers the journal's newest writes after a cursor,
//! as `{head, rows: [{k, writer, eid, prop, ts}]}`, newest first, at most `n`; without `after` it answers only the head (the cursor to ask from). It reads the journal by its KEY (a zero-padded counter), never a scan.
//! (the sibling of the active route, whose header follows:) `GET /ui/fieldvm/active?m=<n>` answers the `m` most recently ACTIVE entities (by the `updated` column), the hidden classes left out,
//! each with the owner it sits under (the eid's colon prefix) when that owner is in the window too. It reads COLUMNS of `c_field` (`k`, `cls`, `updated`) and never a body,
//! so an entity nobody loaded stays unloaded (the route is described in the header of membrane/packs/door_fieldvm.c1f). The seat is the shipped one (barest.packs + the app), no real `claude`, an ephemeral port.
#![cfg(feature = "bin")]
mod common;

use serde_json::{json, Value as J};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

fn cliffvm_bin() -> &'static str { common::bin("cliffvm") }
struct Run { child: Child, _lines: Receiver<String>, port: u16 }
impl Drop for Run {
    // SIGTERM first and wait for the seat to leave on its own: a SIGKILL right after a write can beat the store's flush and the restart then misses the last write (the flaky
    // `the_entity_route_lists_one_entitys_class...`); only a seat that ignores the TERM for 10 s is killed.
    fn drop(&mut self) {
        let _ = std::process::Command::new("kill").arg("-TERM").arg(self.child.id().to_string()).status();
        for _ in 0..200 { if matches!(self.child.try_wait(), Ok(Some(_))) { return; } std::thread::sleep(std::time::Duration::from_millis(50)); }
        let _ = self.child.kill(); let _ = self.child.wait();
    }
}

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn tmp(tag: &str) -> std::path::PathBuf {
    let n = common::unique();
    let d = std::env::temp_dir().join(format!("cliffvm-writes-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}
/// a start on a store another seat has just left can meet its lock for a moment ("database is locked"): try again
fn start(dir: &std::path::Path, facts: &[&str]) -> Run {
    for _ in 0..4 { if let Some(r) = try_start(dir, facts) { return r; } std::thread::sleep(Duration::from_millis(500)); }
    try_start(dir, facts).unwrap_or_else(|| panic!("the door came up: {}", std::fs::read_to_string(dir.join("err.log")).unwrap_or_default()))
}
fn try_start(dir: &std::path::Path, facts: &[&str]) -> Option<Run> {
    let r = repo();
    let list = std::fs::read_to_string(r.join("membrane/apps/barest.packs")).unwrap();
    let packs: Vec<String> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(|n| r.join(format!("membrane/packs/{n}.c1f")).to_string_lossy().to_string()).collect();
    let mut cmd = Command::new(cliffvm_bin());
    cmd.current_dir(dir).arg("run").args(packs).arg(r.join("membrane/apps/barest.c1f")).args(["--store", dir.join("seat.sqlite").to_str().unwrap(), "--port", "0"]);
    for f in facts { cmd.arg("--fact").arg(f); }
    let mut child = cmd.stdout(Stdio::piped()).stderr(std::fs::File::create(dir.join("err.log")).unwrap()).spawn().unwrap();
    let out = child.stdout.take().unwrap();
    let (tx, rx) = channel();
    std::thread::spawn(move || for l in BufReader::new(out).lines().map_while(Result::ok) { if tx.send(l).is_err() { break; } });
    let line = rx.recv_timeout(Duration::from_secs(120)).ok()?;
    let port: u16 = line.rsplit(':').next().unwrap().trim().parse().unwrap();
    Some(Run { child, _lines: rx, port })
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
fn put(port: u16, eid: &str) { call(port, "entity_write", json!({"spec": eid, "prop": "n", "value": 1})); std::thread::sleep(Duration::from_millis(30)); }
fn active(port: u16, q: &str) -> (u16, J) { let (s, b) = http(port, "GET", &format!("/ui/fieldvm/active{q}"), ""); (s, serde_json::from_str(&b).unwrap_or(J::Null)) }
fn writes(port: u16, q: &str) -> (u16, J) { let (s, b) = http(port, "GET", &format!("/ui/fieldvm/writes{q}"), ""); (s, serde_json::from_str(&b).unwrap_or(J::Null)) }
fn machine(port: u16) -> (u16, J) { let (s, b) = http(port, "GET", "/ui/fieldvm/machine", ""); (s, serde_json::from_str(&b).unwrap_or(J::Null)) }
fn rows(a: &J) -> Vec<(String, String)> { a["rows"].as_array().unwrap().iter().map(|r| (r["eid"].as_str().unwrap().to_string(), r["prop"].as_str().unwrap().to_string())).collect() }

#[test]
fn the_writes_route_answers_the_journal_after_a_cursor_newest_first() {
    let dir = tmp("w1");
    let run = start(&dir, &[]);
    // no cursor: only the head (where to ask from), no rows
    let (st, a) = writes(run.port, "?n=50");
    assert_eq!(st, 200, "{a}");
    let head = a["head"].as_str().expect("a head key").to_string();
    assert!(a["rows"].as_array().unwrap().is_empty(), "without `after` there are no rows: {a}");
    put(run.port, "Wr:one"); put(run.port, "Wr:two"); put(run.port, "Wr:three");
    let (st, b) = writes(run.port, &format!("?after={head}&n=50"));
    assert_eq!(st, 200, "{b}");
    let got = rows(&b);
    let pos = |e: &str| got.iter().position(|(x, p)| x == e && p == "n").unwrap_or_else(|| panic!("{e} is in the rows: {got:?}"));
    assert!(pos("Wr:three") < pos("Wr:two") && pos("Wr:two") < pos("Wr:one"), "newest first: {got:?}");
    for r in b["rows"].as_array().unwrap() {
        assert!(r["k"].as_str().unwrap() > head.as_str(), "only rows after the cursor: {r}");
        assert!(r["writer"].is_string() && r["ts"].is_number(), "who wrote it and when: {r}");
    }
    assert!(b["head"].as_str().unwrap() >= b["rows"][0]["k"].as_str().unwrap(), "the head is at or after the newest row");
    // the cap keeps the NEWEST
    let (_, c) = writes(run.port, &format!("?after={head}&n=1"));
    assert_eq!(c["rows"].as_array().unwrap().len(), 1);
    // from the head there is nothing new (until something is written)
    let newest = b["head"].as_str().unwrap().to_string();
    let (_, d) = writes(run.port, &format!("?after={newest}&n=50"));
    assert!(!rows(&d).iter().any(|(e, _)| e.starts_with("Wr:")), "nothing new after the head: {d}");
}

#[test]
fn the_writes_route_needs_a_cap() {
    let dir = tmp("w2");
    let run = start(&dir, &[]);
    for q in ["", "?after=0", "?n=0", "?n=abc"] {
        let (st, a) = writes(run.port, q);
        assert_eq!(st, 400, "{q}: {a}");
    }
}

#[test]
fn the_machine_route_counts_every_namespace_and_class() {
    // `GET /ui/fieldvm/machine` answers the structure of the whole graph in one small answer: a node per namespace (an id's text before `::`; the seat's own, bare ids, are `seat`) and, under it,
    // a node per class with how many entities of it there are: `{nodes: [{id, cls, n, parent, updated}], total}`. It reads columns, never a body.
    let dir = tmp("m1");
    let run = start(&dir, &[]);
    for e in ["Mach:a", "Mach:b", "Mach:c", "other::Mach:d", "other::Thing:e", "Vm:ghost", "Vm:far"] { put(run.port, e); }
    call(run.port, "entity_write", json!({"spec": "Vm:far", "prop": "via", "value": "ghost"}));
    let (st, m) = machine(run.port);
    assert_eq!(st, 200, "{m}");
    let nodes = m["nodes"].as_array().expect("nodes");
    let find = |id: &str| nodes.iter().find(|n| n["id"] == id).unwrap_or_else(|| panic!("{id} in {m}"));
    assert_eq!(find("Ns:seat")["cls"], "Peer");
    assert!(find("Ns:seat")["parent"].is_null(), "a namespace has no owner");
    assert_eq!(find("Ns:seat/Mach")["n"], 3, "three bare Mach entities under the seat");
    assert_eq!(find("Ns:seat/Mach")["parent"], "Ns:seat");
    assert_eq!(find("Ns:seat/Mach")["cls"], "Mach");
    assert_eq!(find("Ns:other/Mach")["n"], 1, "the same class in another namespace is its own node");
    assert_eq!(find("Ns:other/Thing")["parent"], "Ns:other");
    assert!(m["total"].as_u64().unwrap() >= 5, "{m}");
    // a connected peer (a `Vm:<ns>` entity) is a node even when it holds no entity of its own: its writes need a node to come from
    assert_eq!(find("Ns:ghost")["cls"], "Peer");
    assert_eq!(find("Ns:ghost")["n"], 0, "it holds nothing: {m}");
    assert!(find("Ns:ghost")["parent"].is_null(), "a peer the seat reaches itself hangs on nothing (the core)");
    assert_eq!(find("Ns:far")["parent"], "Ns:ghost", "a peer reached THROUGH another (its `via`) hangs on that peer's node: {m}");
    assert!(find("Ns:seat/Mach")["updated"].is_number());
}

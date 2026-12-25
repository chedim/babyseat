//! The seat with the REAL graphlink-fs peer (docs/graph-link.md, section 18b; docs/entity-api.md): a file is `fs::File:<path>` in the peer's graph, a write of its `content` makes the file, a read shows what is
//! on the disk, and removing the entity removes the file. The seat's start, the peer's supervision and its link are the seat's own; the peer is the program of `CLIFFVM_DIST/bin/graphlink-fs`.
#![cfg(all(feature = "bin", unix))]
mod common;

use serde_json::{json, Value as J};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

struct Run { child: Child, _lines: Receiver<String>, port: u16 }
impl Drop for Run { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }
/// the seat is killed, not stopped: its region names are removed here
struct Names(String);
impl Drop for Names { fn drop(&mut self) { for part in ["ctl", "sc", "pc"] { let _ = graphlink_shm::remove_region(&format!("/gl-{}-{part}", self.0)); } } }

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn tmp(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("fs-peer-{tag}-{}-{}", std::process::id(), common::unique()));
    std::fs::create_dir_all(&d).unwrap();
    d.canonicalize().unwrap()
}
fn http(port: u16, path: &str, body: &str) -> (u16, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    s.write_all(format!("POST {path} HTTP/1.1\r\nHost: t\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).unwrap();
    let mut out = vec![]; let _ = s.read_to_end(&mut out);
    let text = String::from_utf8_lossy(&out).to_string();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    (head.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0), body.to_string())
}
fn call(port: u16, tool: &str, args: J) -> String {
    let (st, body) = http(port, "/mcp", &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": args}}).to_string());
    assert_eq!(st, 200, "{body}");
    let r: J = serde_json::from_str(&body).unwrap();
    r["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{r}")).to_string()
}
fn read(port: u16, spec: &str, prop: &str) -> String { call(port, "run_cliff", json!({"code": format!("${{'{}'}}['{}']", spec, prop)})) }
fn until(secs: u64, what: &str, mut ok: impl FnMut() -> bool) { let end = Instant::now() + Duration::from_secs(secs); while !ok() { assert!(Instant::now() < end, "{what}"); std::thread::sleep(Duration::from_millis(100)); } }

/// a seat with the fs peer declared the way the wizard does (the owner's numbers), serving `root`
fn seat(dir: &std::path::Path, root: &std::path::Path, name: &str) -> Run {
    let r = repo();
    let list = std::fs::read_to_string(r.join("membrane/apps/barest.packs")).unwrap();
    let packs: Vec<String> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(|n| r.join(format!("membrane/packs/{n}.c1f")).to_string_lossy().to_string()).collect();
    let argv = json!([common::bin("graphlink-fs"), "serve", "--peer", name, "--ns", "fs", "--root", root.to_str().unwrap(), "--slots", "64", "--key-cap", "128", "--val-cap", "4096", "--epoch", "1", "--spins", "1000000", "--depth", "32", "--nap-ms", "20", "--die-with-parent"]);
    let peers = json!([{"name": name, "ns": "fs", "ring_bytes": 65536, "slots": 64, "key_cap": 128, "val_cap": 4096, "spins": 1_000_000, "depth": 32, "run": {"argv": argv, "restart_wait_s": 1, "max_restarts": 3, "reset_after_s": 60}}]);
    let mut cmd = Command::new(common::bin("cliffvm"));
    cmd.current_dir(dir).arg("run").args(packs).arg(r.join("membrane/apps/barest.c1f")).args(["--store", dir.join("seat.sqlite").to_str().unwrap(), "--port", "0"]);
    cmd.arg("--fact").arg(format!("peers={peers}")).arg("--fact").arg(format!("fs_root={}", root.display()));
    let mut child = cmd.stdout(Stdio::piped()).stderr(std::fs::File::create(dir.join("err.log")).unwrap()).spawn().unwrap();
    let out = child.stdout.take().unwrap();
    let (tx, rx) = channel();
    std::thread::spawn(move || for l in BufReader::new(out).lines().map_while(Result::ok) { if tx.send(l).is_err() { break; } });
    let line = rx.recv_timeout(Duration::from_secs(120)).unwrap_or_else(|_| panic!("the door came up: {}", std::fs::read_to_string(dir.join("err.log")).unwrap_or_default()));
    Run { child, _lines: rx, port: line.rsplit(':').next().unwrap().trim().parse().unwrap() }
}

#[test]
fn a_file_is_written_read_and_deleted_through_the_fs_peers_graph() {
    let (dir, root) = (tmp("seat"), tmp("root"));
    let name = format!("f{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat(&dir, &root, &name);
    until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
    // write: the entity's content is the file
    let r = call(run.port, "entity_write", json!({"spec": "fs::File:notes/a.txt", "prop": "content", "value": "hello\n"}));
    assert!(!r.contains("refused"), "{r}");
    until(30, "the file was never written", || std::fs::read_to_string(root.join("notes/a.txt")).map_or(false, |t| t == "hello\n"));
    // read: the graph shows the disk, also when the disk changes outside
    until(30, "the content was never read back", || read(run.port, "fs::File:notes/a.txt", "content").contains("hello"));
    std::fs::write(root.join("notes/a.txt"), "changed outside\n").unwrap();
    until(30, "a change on the disk never reached the graph", || read(run.port, "fs::File:notes/a.txt", "content").contains("changed outside"));
    // a path outside the root is refused and nothing is made
    let r = call(run.port, "entity_write", json!({"spec": "fs::File:../escape.txt", "prop": "content", "value": "no"}));
    assert!(r.contains("refused") || r.contains("outside"), "{r}");
    assert!(!root.parent().unwrap().join("escape.txt").exists());
    // delete: the entity removed, the file removed
    call(run.port, "run_cliff", json!({"code": "('fs::File:notes/a.txt') = None"}));
    until(30, "the file outlived its entity", || !root.join("notes/a.txt").exists());
}

#[test]
fn an_edit_applied_by_the_seat_lands_through_the_fs_peer() {
    let (dir, root) = (tmp("seat2"), tmp("root2"));
    std::fs::write(root.join("e.txt"), "one\ntwo\nthree\n").unwrap();
    let name = format!("e{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat(&dir, &root, &name);
    until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
    let path = root.join("e.txt").to_string_lossy().to_string();   // absolute: the pack takes the path under the peer's root (the fact fs_root)
    for (p, v) in [("path", json!(path)), ("old", json!("two")), ("new", json!("2"))] { call(run.port, "entity_write", json!({"spec": "Edit:e", "prop": p, "value": v})); }
    until(30, "the draft never became ready", || read(run.port, "Edit:e", "status").contains("ready"));
    call(run.port, "entity_write", json!({"spec": "Edit:e", "prop": "apply", "value": {"id": "a1"}}));
    until(30, "the edit never landed on the disk", || std::fs::read_to_string(root.join("e.txt")).map_or(false, |t| t == "one\n2\nthree\n"));
    until(30, "the edit never said applied", || read(run.port, "Edit:e", "status").contains("applied"));
}

#[test]
fn an_append_and_a_move_go_through_the_fs_peers_graph() {
    let (dir, root) = (tmp("seat-a"), tmp("root-a"));
    let name = format!("f{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat(&dir, &root, &name);
    until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
    // an append is an act: created once, it adds its text to the end of the file
    call(run.port, "entity_write", json!({"spec": "fs::File:log.txt:append:1", "prop": "text", "value": "one\n"}));
    call(run.port, "entity_write", json!({"spec": "fs::File:log.txt:append:2", "prop": "text", "value": "two\n"}));
    until(30, "the appends never landed", || std::fs::read_to_string(root.join("log.txt")).map_or(false, |t| t == "one\ntwo\n"));
    // a move is a create at the new path and a delete of the old one
    call(run.port, "entity_write", json!({"spec": "fs::File:moved/log.txt", "prop": "content", "value": "one\ntwo\n"}));
    call(run.port, "entity_write", json!({"spec": "fs::File:log.txt", "value": null}));
    until(30, "the move never finished", || root.join("moved/log.txt").exists() && !root.join("log.txt").exists());
}

/// the first read of a value of a peer's entity (one the seat has not asked for yet) is answered at once: `null: pending: ...`, and the next read has the value (docs: the first read says pending, ask again).
/// A block whose value is a pending read once answered nothing at all (its reply waited for a value its one-shot setter never read again): the door call hung.
#[test]
fn the_first_read_of_a_peers_value_answers_pending_at_once() {
    let (dir, root) = (tmp("seat-p"), tmp("root-p"));
    let name = format!("g{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat(&dir, &root, &name);
    until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
    call(run.port, "entity_write", json!({"spec": "fs::File:p.txt", "prop": "content", "value": "there\n"}));
    until(30, "the file was never written", || root.join("p.txt").exists());
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "run_cliff", "arguments": {"code": "${'fs::File:p.txt'}['content']"}}}).to_string();
    let t0 = Instant::now();
    let mut s = TcpStream::connect(("127.0.0.1", run.port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    s.write_all(format!("POST /mcp HTTP/1.1\r\nHost: t\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).unwrap();
    let mut out = vec![]; let _ = s.read_to_end(&mut out);
    let text = String::from_utf8_lossy(&out).to_string();
    assert!(text.contains("pending") || text.contains("there"), "the first read answered nothing in {:?}: {text}", t0.elapsed());
    until(30, "the value never came", || read(run.port, "fs::File:p.txt", "content").contains("there"));
}

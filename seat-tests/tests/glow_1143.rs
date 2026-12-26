//! The glow (docs/console-face.md 5f2): ONE seat-side description of what is working and what lights up, in `glow` of `GET /membrane/face?after=<key>`: `working` (the seat's own state: a turn is open, or the head peer is not idle), the events since the last look as rows `{k, eid, kind, at, ns, writer}` (newest first, at most 30), and the constants every renderer applies. Idle: no events. The page, the console and Babydroid draw from it and decide nothing.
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

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn tmp(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("glow-{tag}-{}-{}", std::process::id(), common::unique()));
    std::fs::create_dir_all(&d).unwrap();
    d.canonicalize().unwrap()
}
fn http(port: u16, req: String) -> (u16, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    s.write_all(req.as_bytes()).unwrap();
    let mut out = vec![]; let _ = s.read_to_end(&mut out);
    let text = String::from_utf8_lossy(&out).to_string();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    (head.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0), body.to_string())
}
fn glow(port: u16, query: &str) -> J {
    let (st, body) = http(port, format!("GET /membrane/face{query} HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n"));
    assert_eq!(st, 200, "{body}");
    let f: J = serde_json::from_str(&body).unwrap_or_else(|_| panic!("JSON: {body}"));
    assert!(f.get("activity").is_none(), "the old activity answer is gone: {f}");
    f["glow"].clone()
}
fn call(port: u16, tool: &str, args: J) -> String {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": args}}).to_string();
    let (st, body) = http(port, format!("POST /mcp HTTP/1.1\r\nHost: t\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()));
    assert_eq!(st, 200, "{body}");
    let r: J = serde_json::from_str(&body).unwrap();
    r["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{r}")).to_string()
}
fn write(port: u16, spec: &str, prop: &str, value: J) { call(port, "entity_write", json!({"spec": spec, "prop": prop, "value": value})); }
fn until(secs: u64, what: &str, mut ok: impl FnMut() -> bool) { let end = Instant::now() + Duration::from_secs(secs); while !ok() { assert!(Instant::now() < end, "{what}"); std::thread::sleep(Duration::from_millis(100)); } }

fn seat(dir: &std::path::Path) -> Run {
    let r = repo();
    let list = ["graph", "seat"].iter().map(|f| std::fs::read_to_string(r.join(format!("membrane/apps/{f}.packs"))).unwrap()).collect::<Vec<_>>().join("\n");
    let packs: Vec<String> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(|n| r.join(format!("membrane/packs/{n}.c1f")).to_string_lossy().to_string()).collect();
    let mut cmd = Command::new(common::bin("cliffvm"));
    cmd.current_dir(dir).arg("run").args(packs).arg(r.join("membrane/apps/barest.c1f")).args(["--store", dir.join("seat.sqlite").to_str().unwrap(), "--port", "0"]);
    let mut child = cmd.stdout(Stdio::piped()).stderr(std::fs::File::create(dir.join("err.log")).unwrap()).spawn().unwrap();
    let out = child.stdout.take().unwrap();
    let (tx, rx) = channel();
    std::thread::spawn(move || for l in BufReader::new(out).lines().map_while(Result::ok) { if tx.send(l).is_err() { break; } });
    let line = rx.recv_timeout(Duration::from_secs(120)).unwrap_or_else(|_| panic!("the door came up: {}", std::fs::read_to_string(dir.join("err.log")).unwrap_or_default()));
    Run { child, _lines: rx, port: line.rsplit(':').next().unwrap().trim().parse().unwrap() }
}
/// a turn is open (`Chat:main.open` names the question out, as the reactor's `Reactor.open` does: docs/console-face.md section 2) or closed (none)
fn turn(port: u16, open: bool) { write(port, "Chat:main", "open", if open { json!("r1") } else { J::Null }); }

#[test]
fn working_follows_the_seats_own_state_and_an_idle_seat_has_no_events() {
    let dir = tmp("seat");
    let run = seat(&dir);
    let g = glow(run.port, "");
    // the constants are the seat's: the renderers read them, they carry none of their own
    assert_eq!((g["read_level"].as_f64(), g["write_level"].as_f64(), g["min_gap_s"].as_f64(), g["fade_per_s"].as_f64()), (Some(0.6), Some(1.0), Some(0.7), Some(0.24)), "{g}");
    assert_eq!(g["working"], false, "{g}");
    assert!(g["at"].as_f64().unwrap() > 1.0e9 && g["head"].is_string() && g["rows"].as_array().unwrap().is_empty(), "{g}");
    let head = g["head"].as_str().unwrap().to_string();
    // idle: a write happens and is not an event
    write(run.port, "Probe:idle", "v", json!(1));
    let g = glow(run.port, &format!("?after={head}"));
    assert_eq!(g["working"], false);
    assert!(g["rows"].as_array().unwrap().is_empty(), "no events while the seat is idle: {g}");
    // a turn opens: working says so, from the same fact the page's `busy` reads
    turn(run.port, true);
    until(30, "working never followed the open turn", || glow(run.port, "")["working"] == true);
    turn(run.port, false);
    until(30, "working never followed the closed turn", || glow(run.port, "")["working"] == false);
}

#[test]
fn writes_while_working_are_events_newest_first_in_one_format_and_cut_at_30() {
    let dir = tmp("seat");
    let run = seat(&dir);
    let head = glow(run.port, "")["head"].as_str().unwrap().to_string();
    turn(run.port, true);
    until(30, "never working", || glow(run.port, "")["working"] == true);
    write(run.port, "Probe:a", "v", json!(1));
    write(run.port, "Probe:b", "v", json!(2));
    // the journal is written by the store's own pace: the rows come when it has them
    let mut g = J::Null;
    until(30, "the writes never reached the glow", || { g = glow(run.port, &format!("?after={head}")); g["rows"].as_array().unwrap().iter().any(|r| r["eid"] == "Probe:a") });
    let rows: Vec<&J> = g["rows"].as_array().unwrap().iter().filter(|r| r["kind"] == "write" && r["eid"].as_str().unwrap_or("").starts_with("Probe:")).collect();
    assert_eq!(rows.len(), 2, "{g}");
    assert_eq!(rows[0]["eid"], "Probe:b", "newest first: {g}");
    assert_eq!(rows[1]["eid"], "Probe:a");
    for r in &rows {
        assert!(r["at"].as_f64().unwrap() > 1.0e9 && r["k"].is_string() && r["prop"] == "v", "{r}");
        assert_eq!((r["ns"].as_str(), r["writer"].as_str()), (Some("seat"), Some("seat")), "an entity of the seat's own, written by the seat or a rule: {r}");
    }
    // the next look starts where this one ended: nothing is told twice
    let head2 = g["head"].as_str().unwrap().to_string();
    let again = glow(run.port, &format!("?after={head2}"));
    assert!(again["rows"].as_array().unwrap().iter().all(|r| r["eid"] != "Probe:a" && r["eid"] != "Probe:b"), "{again}");
    // a burst is cut at 30
    for i in 0..45 { write(run.port, &format!("Probe:burst{i}"), "v", json!(i)); }
    let g = glow(run.port, &format!("?after={head2}"));
    assert!(g["rows"].as_array().unwrap().len() <= 30, "{}", g["rows"].as_array().unwrap().len());
    assert_eq!(g["rows"][0]["eid"], "Probe:burst44", "the newest are kept: {g}");
}

#[test]
fn reads_while_working_are_events_of_the_same_format_and_the_seats_own_noise_is_not() {
    let dir = tmp("seat");
    let run = seat(&dir);
    turn(run.port, true);
    let mut k = 0;
    let mut seen = None;
    until(60, "no read ever lit while working", || {
        k += 1; write(run.port, "Chat:main", "waiting", json!([format!("membrane::Chat:main:message:{k}")]));
        let g = glow(run.port, "");
        seen = g["rows"].as_array().unwrap().iter().find(|r| r["kind"] == "read").cloned();
        seen.is_some()
    });
    let r = seen.unwrap();
    assert!(r["at"].as_f64().unwrap() > 1.0e9 && r["k"].is_string() && r["ns"].is_string() && r["writer"] == "seat", "{r}");
    let g = glow(run.port, "");
    assert!(g["rows"].as_array().unwrap().len() <= 30);
    for r in g["rows"].as_array().unwrap() { let e = r["eid"].as_str().unwrap(); assert!(!e.starts_with("Face:") && !e.starts_with("Request:") && !e.contains("File:"), "{r}"); }
    // the seat is idle again: no events, whatever the engine still counts
    turn(run.port, false);
    until(30, "idle", || glow(run.port, "")["working"] == false);
    assert!(glow(run.port, "")["rows"].as_array().unwrap().is_empty());
}

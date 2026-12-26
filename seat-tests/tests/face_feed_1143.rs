//! The face feed (docs/console-face.md 5f): the seat started with the boot fact `face_ns` writes what Memo feels and does as files under the fs peer's root (`face/mood.json`, `face/status.txt`). The peer is the REAL graphlink-fs program of `CLIFFVM_DIST/bin/graphlink-fs`; the seat's start, the peer's supervision and its link are the seat's own.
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
fn seat(dir: &std::path::Path, root: &std::path::Path, name: &str) -> Run { seat_with(dir, root, name, true) }
fn seat_with(dir: &std::path::Path, root: &std::path::Path, name: &str, face: bool) -> Run {
    let r = repo();
    // the packs the way the launcher loads them: the common graph's (apps/graph.packs), then the seat's (apps/seat.packs); Memo runs so, not on barest.packs
    let list = ["graph", "seat"].iter().map(|f| std::fs::read_to_string(r.join(format!("membrane/apps/{f}.packs"))).unwrap()).collect::<Vec<_>>().join("\n");
    let packs: Vec<String> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(|n| r.join(format!("membrane/packs/{n}.c1f")).to_string_lossy().to_string()).collect();
    let argv = json!([common::bin("graphlink-fs"), "serve", "--peer", name, "--ns", "fs", "--root", root.to_str().unwrap(), "--queue-bytes", "1048576", "--window", "64", "--stall-s", "60", "--reassembly-bytes", "1048576", "--nap-ms", "20", "--die-with-parent"]);
    let peers = json!([{"name": name, "ns": "fs", "ring_bytes": 65536, "v2": {"queue_bytes": 1048576, "window": 64, "reassembly_bytes": 1048576, "stall_s": 60}, "run": {"argv": argv, "restart_wait_s": 1, "max_restarts": 3, "reset_after_s": 60}}]);
    let mut cmd = Command::new(common::bin("cliffvm"));
    cmd.current_dir(dir).arg("run").args(packs).arg(r.join("membrane/apps/barest.c1f")).args(["--store", dir.join("seat.sqlite").to_str().unwrap(), "--port", "0"]);
    cmd.arg("--fact").arg(format!("peers={peers}")).arg("--fact").arg(format!("fs_root={}", root.display()));
    if face { cmd.arg("--fact").arg("face_ns=fs"); }
    let mut child = cmd.stdout(Stdio::piped()).stderr(std::fs::File::create(dir.join("err.log")).unwrap()).spawn().unwrap();
    let out = child.stdout.take().unwrap();
    let (tx, rx) = channel();
    std::thread::spawn(move || for l in BufReader::new(out).lines().map_while(Result::ok) { if tx.send(l).is_err() { break; } });
    let line = rx.recv_timeout(Duration::from_secs(120)).unwrap_or_else(|_| panic!("the door came up: {}", std::fs::read_to_string(dir.join("err.log")).unwrap_or_default()));
    Run { child, _lines: rx, port: line.rsplit(':').next().unwrap().trim().parse().unwrap() }
}

fn parsed(root: &std::path::Path, rel: &str) -> Option<J> { serde_json::from_str(&std::fs::read_to_string(root.join(rel)).ok()?).ok() }

#[test]
fn the_mood_and_the_state_of_memo_are_files_under_the_fs_peers_root() {
    let (dir, root) = (tmp("seat"), tmp("root"));
    let name = format!("f{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat(&dir, &root, &name);
    until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
    // the mood is written with the dials of Mood:main (no sentence yet: neutral) and a beat
    until(60, "face/mood.json was never written", || parsed(&root, "face/mood.json").is_some());
    let m = parsed(&root, "face/mood.json").unwrap();
    assert_eq!(m["word"], "neutral", "{m}");
    let neutral: J = serde_json::from_str(&read(run.port, "Mood:main", "dials")).unwrap();
    assert_eq!(m["dials"], neutral, "the file carries the dials of the mood");
    assert!(m["weights"].as_object().map_or(false, |w| w.is_empty()), "no word is near: {m}");
    assert!(m["at"].as_f64().unwrap() > 1.0e9, "the beat is a time: {m}");
    // the beat moves: the file is rewritten while the seat runs
    let at0 = m["at"].as_f64().unwrap();
    until(60, "face/mood.json never moved with the beat", || parsed(&root, "face/mood.json").map_or(false, |m| m["at"].as_f64().unwrap_or(0.0) > at0));
    // the state, as a line
    until(30, "face/status.txt was never written", || std::fs::read_to_string(root.join("face/status.txt")).map_or(false, |t| t == "memo: idle"));
    // a message waits for an answer: the line says so, and says idle again when it is answered
    call(run.port, "entity_write", json!({"spec": "Chat:main", "prop": "waiting", "value": ["membrane::Chat:main:message:9"]}));
    until(30, "the line never said waiting", || std::fs::read_to_string(root.join("face/status.txt")).map_or(false, |t| t == "memo: waiting 1"));
    call(run.port, "entity_write", json!({"spec": "Chat:main", "prop": "waiting", "value": []}));
    until(30, "the line never said idle again", || std::fs::read_to_string(root.join("face/status.txt")).map_or(false, |t| t == "memo: idle"));
}

#[test]
fn the_mood_file_says_whether_the_seat_is_paused() {
    let (dir, root) = (tmp("seat"), tmp("root"));
    let name = format!("f{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat(&dir, &root, &name);
    until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
    until(60, "face/mood.json was never written", || parsed(&root, "face/mood.json").is_some());
    // not paused: the key is there and false (a player that finds no key could not tell "running" from "an old file")
    assert_eq!(parsed(&root, "face/mood.json").unwrap()["paused"], false, "a running seat says paused false");
    // the pause flag of the door (packs/door_state.c1f): the file says so at once, and says running again when it is lifted
    call(run.port, "entity_write", json!({"spec": "membrane::Pause:main", "prop": "paused", "value": true}));
    until(30, "the mood file never said paused", || parsed(&root, "face/mood.json").map_or(false, |m| m["paused"] == true));
    call(run.port, "entity_write", json!({"spec": "membrane::Pause:main", "prop": "paused", "value": false}));
    until(30, "the mood file never said running again", || parsed(&root, "face/mood.json").map_or(false, |m| m["paused"] == false));
}

/// the numbers of two JSON values are compared as numbers (0 and 0.0 are the same constant), the rest as they are
fn same(a: &J, b: &J) -> bool {
    match (a, b) {
        (J::Number(x), J::Number(y)) => x.as_f64() == y.as_f64(),
        (J::Array(x), J::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        (J::Object(x), J::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).map_or(false, |w| same(v, w))),
        _ => a == b,
    }
}

#[test]
fn the_characters_are_entities_of_the_graph_and_the_console_is_told_the_one_that_is_drawn() {
    let (dir, root) = (tmp("seat"), tmp("root"));
    let name = format!("f{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat(&dir, &root, &name);
    until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
    // one Character:<name> for each record of characters.json (the canonical copy: tests/fixtures/face), the record as the file has it
    let file: J = serde_json::from_str(&std::fs::read_to_string(repo().join("tests/fixtures/face/characters.json")).unwrap()).unwrap();
    assert_eq!(file.as_object().unwrap().len(), 32);
    for (n, rec) in file.as_object().unwrap() {
        until(60, &format!("Character:{n} was never made"), || read(run.port, &format!("Character:{n}"), "name").trim_matches('"') == n.as_str());
        let text = read(run.port, &format!("Character:{n}"), "data");
        let got: J = serde_json::from_str(&text).unwrap_or(J::Null);
        assert!(same(&got, rec), "Character:{n} is the record of the file: the seat said {} bytes: {}", text.len(), text.chars().take(300).collect::<String>());
    }
    // the vulcan is the base of the data
    let base: J = serde_json::from_str(&std::fs::read_to_string(repo().join("tests/fixtures/face/base.json")).unwrap()).unwrap();
    assert!(same(&serde_json::from_str(&read(run.port, "FaceData:main", "base")).unwrap(), &base));
    // a fresh seat is born as Bit, and the console is told the name in the fs root, beside age.json
    assert_eq!(read(run.port, "Face:main", "shown").trim_matches('"'), "bit");
    until(60, "face/character.json was never written", || parsed(&root, "face/character.json").is_some());
    assert_eq!(parsed(&root, "face/character.json").unwrap(), json!({"name": "bit"}));
    // the setting names another character of the graph: it is drawn, and the file says so
    call(run.port, "entity_write", json!({"spec": "membrane::Setting:face.character", "prop": "current", "value": "owl"}));
    until(30, "the file never said owl", || parsed(&root, "face/character.json").map_or(false, |m| m["name"] == "owl"));
    assert_eq!(read(run.port, "Face:main", "shown").trim_matches('"'), "owl");
    // a name with no entity falls back to the baby, with no error
    call(run.port, "entity_write", json!({"spec": "membrane::Setting:face.character", "prop": "current", "value": "no-such-character"}));
    until(30, "the file never fell back to the baby", || parsed(&root, "face/character.json").map_or(false, |m| m["name"] == "baby"));
    assert_eq!(read(run.port, "Face:main", "shown").trim_matches('"'), "baby");
}

#[test]
fn a_seat_with_no_face_ns_writes_no_face_files() {
    let (dir, root) = (tmp("seat-n"), tmp("root-n"));
    let name = format!("f{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat_with(&dir, &root, &name, false);
    until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
    std::thread::sleep(Duration::from_secs(12));   // more than two beats
    assert!(!root.join("face").exists(), "no face_ns: nothing is written");
}

#[test]
fn face_main_is_there_after_the_seat_is_started_again_on_the_same_store() {
    let (dir, root) = (tmp("seat-r"), tmp("root-r"));
    let name = format!("f{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    for round in 0..2 {
        let run = seat(&dir, &root, &name);
        until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
        until(30, &format!("Face:main is not there after start {round}"), || read(run.port, "Face:main", "kind").contains("face"));
        until(60, &format!("face/mood.json was not written after start {round}"), || parsed(&root, "face/mood.json").is_some());
        std::fs::remove_dir_all(root.join("face")).unwrap();
    }
}

#[test]
fn the_age_follows_the_journal_on_a_log_scale_and_never_falls() {
    let (dir, root) = (tmp("seat-g"), tmp("root-g"));
    let name = format!("f{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat(&dir, &root, &name);
    until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
    until(60, "face/age.json was never written", || parsed(&root, "face/age.json").is_some());
    let num = |prop: &str| -> f64 { read(run.port, "Face:main", prop).trim().parse().unwrap_or_else(|_| panic!("{prop} is not a number")) };
    // the place on the log scale between the two anchors, of the rows the journal has
    let (rows, from, to) = (num("rows"), num("age_from"), num("age_to"));
    assert!(rows > 0.0 && from < to, "the journal has rows ({rows}) and the anchors are ordered");
    let want = ((rows.ln() - from.ln()) / (to.ln() - from.ln())).clamp(0.0, 1.0);
    let a = parsed(&root, "face/age.json").unwrap();
    assert!((a["age"].as_f64().unwrap() - want).abs() < 0.02, "age.json says {a}, the scale says {want} for {rows} rows");
    assert!(a["at"].as_f64().unwrap() > 1.0e9, "the beat is a time: {a}");
    assert!(a.get("reset").is_none(), "the seat never says reset: {a}");
    // the age was once higher (the store keeps the highest): the file and the entity keep it while the journal says less
    call(run.port, "entity_write", json!({"spec": "Face:main", "prop": "age_top", "value": 0.9}));
    until(30, "the age never rose to the highest kept", || parsed(&root, "face/age.json").map_or(false, |a| (a["age"].as_f64().unwrap_or(0.0) - 0.9).abs() < 1e-9));
    assert!(num("age_now") < 0.9, "the journal alone says less than the highest kept");
    std::thread::sleep(Duration::from_secs(12));   // more than two beats
    assert!((parsed(&root, "face/age.json").unwrap()["age"].as_f64().unwrap() - 0.9).abs() < 1e-9, "the age does not fall");
}

#[test]
fn the_touch_the_host_writes_is_read_back_into_the_face() {
    let (dir, root) = (tmp("seat-t"), tmp("root-t"));
    let name = format!("f{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    // the host's program writes the file on its own: the peer was never told about it
    std::fs::create_dir_all(root.join("face")).unwrap();
    std::fs::write(root.join("face/touch.json"), "{\"down\": false, \"x\": 0, \"y\": 0, \"fingers\": 0, \"at\": 1.0}").unwrap();
    let run = seat(&dir, &root, &name);
    until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
    until(60, "the touch at rest never reached Face:main", || read(run.port, "Face:main", "touch").contains("\"fingers\": 0"));
    assert_eq!(std::fs::read_to_string(root.join("face/touch.json")).unwrap(), "{\"down\": false, \"x\": 0, \"y\": 0, \"fingers\": 0, \"at\": 1.0}", "the seat leaves the host's file alone");
    std::fs::write(root.join("face/touch.json"), "{\"down\": true, \"x\": 90, \"y\": 12, \"fingers\": 1, \"at\": 2.0}").unwrap();
    until(30, "the touch never reached Face:main", || read(run.port, "Face:main", "touch").contains("\"fingers\": 1"));
    // a host that has not made the file yet: the face reads nothing, and the touch comes when the file does
    let (dir2, root2) = (tmp("seat-t2"), tmp("root-t2"));
    let run2 = seat(&dir2, &root2, &format!("{name}b"));
    let _names2 = Names(format!("{name}b"));
    until(60, "the fs peer never came up", || read(run2.port, "Vm:fs", "link").contains("up"));
    until(30, "the face has no touch before the host makes the file", || !read(run2.port, "Face:main", "touch").contains("fingers"));
    std::fs::create_dir_all(root2.join("face")).unwrap();
    std::fs::write(root2.join("face/touch.json"), "{\"down\": true, \"x\": 5, \"y\": 6, \"fingers\": 2, \"at\": 3.0}").unwrap();
    until(30, "a touch file made later never reached Face:main", || read(run2.port, "Face:main", "touch").contains("\"fingers\": 2"));
}

#[test]
fn a_cue_the_seat_sets_is_a_file_the_head_reads_and_is_let_go_so_the_same_cue_can_come_again() {
    // docs/console-face.md 5j: `Face:main.cue = 'done'` makes `face/cue.json` = {"cue", "at"}; `at` is the clock of the write, so the same name written again is a new event
    let (dir, root) = (tmp("seat-c"), tmp("root-c"));
    let name = format!("f{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat(&dir, &root, &name);
    until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
    // no cue yet: the file says nothing (an empty name), so a head that starts has nothing to play
    until(60, "face/cue.json was never written", || parsed(&root, "face/cue.json").is_some());
    let c0 = parsed(&root, "face/cue.json").unwrap();
    assert_eq!(c0["cue"], "", "no cue was set: {c0}");
    // one write, no tool: the cue is the file
    call(run.port, "entity_write", json!({"spec": "Face:main", "prop": "cue", "value": "done"}));
    until(30, "the cue never reached face/cue.json", || parsed(&root, "face/cue.json").map_or(false, |c| c["cue"] == "done"));
    let c1 = parsed(&root, "face/cue.json").unwrap();
    assert!(c1["at"].as_f64().unwrap() > 1.0e9, "`at` is the clock of the write: {c1}");
    // the beat lets the cue go (the engine drops a write that changes nothing): the file says no cue, and the same name written again is a new event with a new `at`
    until(40, "the cue was never let go", || parsed(&root, "face/cue.json").map_or(false, |c| c["cue"] == ""));
    call(run.port, "entity_write", json!({"spec": "Face:main", "prop": "cue", "value": "done"}));
    until(30, "the same cue again never moved `at`", || parsed(&root, "face/cue.json").map_or(false, |c| c["cue"] == "done" && c["at"].as_f64().unwrap_or(0.0) > c1["at"].as_f64().unwrap()));
    // another name
    call(run.port, "entity_write", json!({"spec": "Face:main", "prop": "cue", "value": "notify"}));
    until(30, "the next cue never reached face/cue.json", || parsed(&root, "face/cue.json").map_or(false, |c| c["cue"] == "notify"));
}

#[test]
fn the_activity_of_the_seat_is_a_file_the_console_lights_its_graph_from() {
    let (dir, root) = (tmp("seat"), tmp("root"));
    let name = format!("f{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat(&dir, &root, &name);
    until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
    until(60, "face/activity.json was never written", || parsed(&root, "face/activity.json").is_some());
    // work on the graph: a getter reads and a setter fires on an entity of the seat's own (not the face's, the requests' or the files')
    let busy = |run: &Run, v: &str| call(run.port, "entity_write", json!({"spec": "Chat:main", "prop": "waiting", "value": [v]}));
    let mut k = 0;
    until(60, "the file never carried a row of the work", || {
        k += 1; busy(&run, &format!("membrane::Chat:main:message:{k}"));
        parsed(&root, "face/activity.json").map_or(false, |a| a["rows"].as_array().map_or(false, |r| !r.is_empty()))
    });
    let a = parsed(&root, "face/activity.json").unwrap();
    assert!(a["at"].as_f64().unwrap() > 1.0e9, "a window with rows says when: {a}");
    for r in a["rows"].as_array().unwrap() {
        assert!(r["kind"] == "getter" || r["kind"] == "setter", "the player's two kinds: {r}");
        let eid = r["eid"].as_str().unwrap();
        assert!(r["n"].as_f64().unwrap() >= 1.0 && r["prop"].is_string(), "{r}");
        assert!(!eid.starts_with("Face:") && !eid.starts_with("Request:") && !eid.contains("File:"), "the seat's own noise is not a row: {r}");
    }
    assert!(a["rows"].as_array().unwrap().len() <= 30, "the rows are cut");
    call(run.port, "entity_write", json!({"spec": "Chat:main", "prop": "waiting", "value": []}));
    // the rows are the busiest first: the work above (n of the waiting chain) is ahead of the beats of the idle seat (n 1 each), so a player can tell them apart by n
    assert!(a["rows"][0]["n"].as_f64().unwrap() >= a["rows"].as_array().unwrap().last().unwrap()["n"].as_f64().unwrap(), "busiest first: {a}");
}

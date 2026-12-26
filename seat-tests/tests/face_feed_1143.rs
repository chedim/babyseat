//! The face feed (docs/console-face.md 5f): the console asks the door, about once a second, `GET /membrane/face` and gets what Memo is, feels and does (the character, whether the seat is paused, the mood, the mic, the cue, the age, the status line, the activity rows); a request that fails is a seat that is gone. The seat writes NO face file. The one file left is the console's `face/touch.json` that the seat reads through the REAL graphlink-fs program of `CLIFFVM_DIST/bin/graphlink-fs`.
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
fn face(port: u16) -> J {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    s.write_all(b"GET /membrane/face HTTP/1.1\r\nHost: t\r\nConnection: close\r\n\r\n").unwrap();
    let mut out = vec![]; let _ = s.read_to_end(&mut out);
    let text = String::from_utf8_lossy(&out).to_string();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    assert!(head.starts_with("HTTP/1.1 200"), "the route answers 200: {head} {body}");
    serde_json::from_str(body).unwrap_or_else(|_| panic!("the route answers JSON: {body}"))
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


#[test]
fn the_route_answers_what_memo_is_and_feels_and_the_seat_writes_no_face_file() {
    let (dir, root) = (tmp("seat"), tmp("root"));
    let name = format!("f{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat(&dir, &root, &name);
    until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
    // the mood with the dials of Mood:main (no sentence yet: neutral), the status line, the character, a beat and the time
    until(60, "the route never answered the face", || face(run.port)["mood"]["word"] == "neutral");
    let f = face(run.port);
    let neutral: J = serde_json::from_str(&read(run.port, "Mood:main", "dials")).unwrap();
    assert!(same(&f["mood"]["dials"], &neutral), "the answer carries the dials of the mood: {f}");
    assert!(f["mood"]["weights"].as_object().map_or(false, |w| w.is_empty()), "no word is near: {f}");
    assert!(f["mood"]["at"].as_f64().unwrap() > 1.0e9 && f["at"].as_f64().unwrap() > 1.0e9, "a beat and a time: {f}");
    assert_eq!(f["status"], "memo: idle");
    // the text getters the Babydroid app reads with entity_read stay: the mood as JSON text and the status line
    let mf = read(run.port, "Face:main", "mood_file");
    assert!(mf.contains("neutral") && mf.contains("dials") && mf.contains("weights"), "mood_file: {mf}");
    assert!(read(run.port, "Face:main", "status_file").contains("memo: idle"), "status_file");
    assert_eq!(f["state"], "idle");
    assert_eq!(f["character"], "bit", "a fresh seat is Bit, the default character");
    assert_eq!(f["paused"], false);
    assert_eq!(f["muted"], true, "the microphone is muted unless a voice peer says it listens");
    assert_eq!(f["cue"]["cue"], "");
    assert!(f["activity"].is_object() && f["activity"]["rows"].is_array(), "{f}");
    // a message waits for an answer: the line says so, and says idle again when it is answered
    call(run.port, "entity_write", json!({"spec": "Chat:main", "prop": "waiting", "value": ["membrane::Chat:main:message:9"]}));
    until(30, "the line never said waiting", || face(run.port)["status"] == "memo: waiting 1");
    call(run.port, "entity_write", json!({"spec": "Chat:main", "prop": "waiting", "value": []}));
    until(30, "the line never said idle again", || face(run.port)["status"] == "memo: idle");
    // the pause flag of the door (packs/door_state.c1f): the answer says so at once, and says running again when it is lifted
    call(run.port, "entity_write", json!({"spec": "membrane::Pause:main", "prop": "paused", "value": true}));
    until(30, "the answer never said paused", || { let f = face(run.port); f["paused"] == true && f["mood"]["paused"] == true });
    call(run.port, "entity_write", json!({"spec": "membrane::Pause:main", "prop": "paused", "value": false}));
    until(30, "the answer never said running again", || face(run.port)["paused"] == false);
    // the seat writes no face file: more than two beats with the peer up, and nothing of the old feed is on the disk
    std::thread::sleep(Duration::from_secs(12));
    for old in ["mood.json", "status.txt", "age.json", "cue.json", "mic.json", "character.json", "activity.json"] {
        assert!(!root.join("face").join(old).exists(), "the seat writes no face/{old}");
    }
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
fn the_characters_are_entities_of_the_graph_and_the_route_tells_the_console_the_one_that_is_drawn() {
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
    // a fresh seat is born as Bit, and the console is told it by the route
    assert_eq!(read(run.port, "Face:main", "shown").trim_matches('"'), "bit");
    let f = face(run.port);
    assert!(f["character"] == "bit" && f["shown"] == "bit", "{f}");
    // the setting names another character of the graph: it is drawn, and the route says so
    call(run.port, "entity_write", json!({"spec": "membrane::Setting:face.character", "prop": "current", "value": "owl"}));
    until(30, "the route never said owl", || face(run.port)["character"] == "owl");
    assert_eq!(face(run.port)["shown"], "owl");
    // a name with no entity: `character` is the setting as it is, `shown` falls back to the baby, with no error
    call(run.port, "entity_write", json!({"spec": "membrane::Setting:face.character", "prop": "current", "value": "no-such-character"}));
    until(30, "the route never fell back to the baby", || face(run.port)["shown"] == "baby");
    assert_eq!(face(run.port)["character"], "no-such-character");
}

#[test]
fn a_seat_with_no_face_ns_still_answers_the_route_and_reads_no_touch() {
    let (dir, root) = (tmp("seat-n"), tmp("root-n"));
    let name = format!("f{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat_with(&dir, &root, &name, false);
    until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
    until(60, "the route never answered the face", || face(run.port)["status"] == "memo: idle");
    std::thread::sleep(Duration::from_secs(12));   // more than two beats
    assert!(!root.join("face").exists(), "no face_ns: nothing is written");
}

#[test]
fn face_main_answers_after_the_seat_is_started_again_on_the_same_store() {
    let (dir, root) = (tmp("seat-r"), tmp("root-r"));
    let name = format!("f{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    for round in 0..2 {
        let run = seat(&dir, &root, &name);
        until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
        until(30, &format!("Face:main is not there after start {round}"), || read(run.port, "Face:main", "kind").contains("face"));
        until(60, &format!("the route did not answer after start {round}"), || face(run.port)["state"] == "idle");
    }
}

#[test]
fn the_age_follows_the_journal_on_a_log_scale_and_never_falls() {
    let (dir, root) = (tmp("seat-g"), tmp("root-g"));
    let name = format!("f{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat(&dir, &root, &name);
    until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
    until(60, "the route never answered the age", || face(run.port)["age"]["at"].as_f64().unwrap_or(0.0) > 1.0e9);
    let num = |prop: &str| -> f64 { read(run.port, "Face:main", prop).trim().parse().unwrap_or_else(|_| panic!("{prop} is not a number")) };
    // the place on the log scale between the two anchors, of the rows the journal has
    let (rows, from, to) = (num("rows"), num("age_from"), num("age_to"));
    assert!(rows > 0.0 && from < to, "the journal has rows ({rows}) and the anchors are ordered");
    let want = ((rows.ln() - from.ln()) / (to.ln() - from.ln())).clamp(0.0, 1.0);
    let a = face(run.port)["age"].clone();
    assert!((a["age"].as_f64().unwrap() - want).abs() < 0.02, "the route says {a}, the scale says {want} for {rows} rows");
    assert!(a.get("reset").is_none(), "the seat never says reset: {a}");
    // the age was once higher (the store keeps the highest): the route keeps it while the journal says less
    call(run.port, "entity_write", json!({"spec": "Face:main", "prop": "age_top", "value": 0.9}));
    until(30, "the age never rose to the highest kept", || (face(run.port)["age"]["age"].as_f64().unwrap_or(0.0) - 0.9).abs() < 1e-9);
    assert!(num("age_now") < 0.9, "the journal alone says less than the highest kept");
    std::thread::sleep(Duration::from_secs(12));   // more than two beats
    assert!((face(run.port)["age"]["age"].as_f64().unwrap() - 0.9).abs() < 1e-9, "the age does not fall");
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
fn a_cue_the_seat_sets_is_in_the_answer_and_is_let_go_so_the_same_cue_can_come_again() {
    // docs/console-face.md 5j: `Face:main.cue = 'done'` makes the answer's `cue` = {"cue", "at"}; `at` is the clock of the write, so the same name written again is a new event
    let (dir, root) = (tmp("seat-c"), tmp("root-c"));
    let name = format!("f{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat(&dir, &root, &name);
    until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
    // no cue yet: an empty name, so a head that starts has nothing to play
    until(60, "the route never answered", || face(run.port)["cue"].is_object());
    assert_eq!(face(run.port)["cue"]["cue"], "", "no cue was set");
    // one write, no tool: the cue is in the answer
    call(run.port, "entity_write", json!({"spec": "Face:main", "prop": "cue", "value": "done"}));
    until(30, "the cue never reached the answer", || face(run.port)["cue"]["cue"] == "done");
    let c1 = face(run.port)["cue"].clone();
    assert!(c1["at"].as_f64().unwrap() > 1.0e9, "`at` is the clock of the write: {c1}");
    // the beat lets the cue go (the engine drops a write that changes nothing): no cue, and the same name written again is a new event with a new `at`
    until(40, "the cue was never let go", || face(run.port)["cue"]["cue"] == "");
    call(run.port, "entity_write", json!({"spec": "Face:main", "prop": "cue", "value": "done"}));
    until(30, "the same cue again never moved `at`", || { let c = face(run.port)["cue"].clone(); c["cue"] == "done" && c["at"].as_f64().unwrap_or(0.0) > c1["at"].as_f64().unwrap() });
    // another name
    call(run.port, "entity_write", json!({"spec": "Face:main", "prop": "cue", "value": "notify"}));
    until(30, "the next cue never reached the answer", || face(run.port)["cue"]["cue"] == "notify");
}

#[test]
fn the_activity_of_the_seat_is_in_the_answer_the_console_lights_its_graph_from() {
    let (dir, root) = (tmp("seat"), tmp("root"));
    let name = format!("f{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat(&dir, &root, &name);
    until(60, "the fs peer never came up", || read(run.port, "Vm:fs", "link").contains("up"));
    // work on the graph: a getter reads and a setter fires on an entity of the seat's own (not the face's, the requests' or the files')
    let busy = |run: &Run, v: &str| call(run.port, "entity_write", json!({"spec": "Chat:main", "prop": "waiting", "value": [v]}));
    let mut k = 0;
    until(60, "the answer never carried a row of the work", || {
        k += 1; busy(&run, &format!("membrane::Chat:main:message:{k}"));
        face(run.port)["activity"]["rows"].as_array().map_or(false, |r| !r.is_empty())
    });
    let a = face(run.port)["activity"].clone();
    assert!(a["at"].as_f64().unwrap() > 1.0e9, "a window with rows says when: {a}");
    for r in a["rows"].as_array().unwrap() {
        assert!(r["kind"] == "getter" || r["kind"] == "setter", "the player's two kinds: {r}");
        let eid = r["eid"].as_str().unwrap();
        assert!(r["n"].as_f64().unwrap() >= 1.0 && r["prop"].is_string(), "{r}");
        assert!(!eid.starts_with("Face:") && !eid.starts_with("Request:") && !eid.contains("File:"), "the seat's own noise is not a row: {r}");
    }
    assert!(a["rows"].as_array().unwrap().len() <= 30, "the rows are cut");
    call(run.port, "entity_write", json!({"spec": "Chat:main", "prop": "waiting", "value": []}));
    // the rows are the busiest first: the work above is ahead of the beats of the idle seat (n 1 each), so a player can tell them apart by n
    assert!(a["rows"][0]["n"].as_f64().unwrap() >= a["rows"].as_array().unwrap().last().unwrap()["n"].as_f64().unwrap(), "busiest first: {a}");
}

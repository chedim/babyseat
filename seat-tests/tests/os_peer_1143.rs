//! The seat with the REAL graphlink-os peer, the program of `CLIFFVM_DIST/bin/graphlink-os` (the one the pinned release ships): what the model's help says about running a program is run here as written
//! (`membrane/apps/barest.c1f/help/os.md`, `staged.md`): `argv` of a new `os::Process:<key>`, then the KEY in `os::Processes:running.members`; the peer refuses the entity id there, as the help says (#1143).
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
    let d = std::env::temp_dir().join(format!("os-peer-{tag}-{}-{}", std::process::id(), common::unique()));
    std::fs::create_dir_all(&d).unwrap();
    d.canonicalize().unwrap()
}
fn http(port: u16, path: &str, body: &str) -> (u16, String) { http_t(port, path, body, 60) }
fn http_t(port: u16, path: &str, body: &str, secs: u64) -> (u16, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(secs))).unwrap();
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
/// one short try of a read: empty while the door has not answered (the peer is still coming up), so a wait can try again
fn probe(port: u16, spec: &str, prop: &str) -> String {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "run_cliff", "arguments": {"code": format!("${{'{}'}}['{}']", spec, prop)}}}).to_string();
    let (st, b) = std::net::TcpStream::connect(("127.0.0.1", port)).map(|_| http_t(port, "/mcp", &body, 5)).unwrap_or((0, String::new()));
    if st != 200 { return String::new(); }
    serde_json::from_str::<J>(&b).ok().and_then(|r| r["result"]["content"][0]["text"].as_str().map(str::to_string)).unwrap_or_default()
}
fn read(port: u16, spec: &str, prop: &str) -> String { call(port, "run_cliff", json!({"code": format!("${{'{}'}}['{}']", spec, prop)})) }
fn until(secs: u64, what: &str, mut ok: impl FnMut() -> bool) { let end = Instant::now() + Duration::from_secs(secs); while !ok() { assert!(Instant::now() < end, "{what}"); std::thread::sleep(Duration::from_millis(100)); } }

/// a seat with the os peer declared the way the wizard does (the owner's numbers: the peer also publishes the processes of the host, thousands of slots)
fn seat(dir: &std::path::Path, name: &str) -> Run {
    let r = repo();
    let list = std::fs::read_to_string(r.join("membrane/apps/barest.packs")).unwrap();
    let packs: Vec<String> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(|n| r.join(format!("membrane/packs/{n}.c1f")).to_string_lossy().to_string()).collect();
    let argv = json!([common::bin("graphlink-os"), "serve", "--peer", name, "--ns", "os", "--queue-bytes", "1048576", "--window", "64", "--stall-s", "60", "--reassembly-bytes", "1048576", "--nap-ms", "20", "--die-with-parent"]);
    let peers = json!([{"name": name, "ns": "os", "ring_bytes": 65536, "v2": {"queue_bytes": 1048576, "window": 64, "reassembly_bytes": 1048576, "stall_s": 60}, "run": {"argv": argv, "restart_wait_s": 1, "max_restarts": 3, "reset_after_s": 60}}]);
    let mut cmd = Command::new(common::bin("cliffvm"));
    cmd.current_dir(dir).arg("run").args(packs).arg(r.join("membrane/apps/barest.c1f")).args(["--store", dir.join("seat.sqlite").to_str().unwrap(), "--port", "0"]);
    cmd.arg("--fact").arg(format!("peers={peers}"));
    let mut child = cmd.stdout(Stdio::piped()).stderr(std::fs::File::create(dir.join("err.log")).unwrap()).spawn().unwrap();
    let out = child.stdout.take().unwrap();
    let (tx, rx) = channel();
    std::thread::spawn(move || for l in BufReader::new(out).lines().map_while(Result::ok) { if tx.send(l).is_err() { break; } });
    let line = rx.recv_timeout(Duration::from_secs(120)).unwrap_or_else(|_| panic!("the door came up: {}", std::fs::read_to_string(dir.join("err.log")).unwrap_or_default()));
    Run { child, _lines: rx, port: line.rsplit(':').next().unwrap().trim().parse().unwrap() }
}


/// the route of `help/os.md` and `help/staged.md`, as written: `argv` makes the Process, the KEY in `members` runs it, its `status` ends `exited` with the program's `output`
#[test]
fn a_program_is_run_by_its_key_as_the_help_says() {
    let dir = tmp("seat");
    let name = format!("o{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat(&dir, &name);
    until(120, "the os peer never came up", || probe(run.port, "Vm:os", "link").contains("up"));
    let r = call(run.port, "entity_write", json!({"spec": "os::Process:k1", "prop": "argv", "value": ["echo", "from the help"]}));
    assert!(!r.contains("refused"), "{r}");
    let r = call(run.port, "entity_write", json!({"spec": "os::Processes:running", "prop": "members", "value": ["k1"]}));
    assert!(!r.contains("refused"), "{r}");
    until(30, "the program never ended", || read(run.port, "os::Process:k1", "status").contains("exited"));
    until(30, &format!("the output of the program never came: {}", read(run.port, "os::Process:k1", "output")), || read(run.port, "os::Process:k1", "output").contains("from the help"));
}

/// a machine-info program the REAL peer ran is read into `Machine:self` (docs/machine.md): the fact is there after the peer is done with it, and the banner says it
#[test]
fn a_machine_info_program_the_real_peer_ran_is_kept_in_machine_self() {
    let dir = tmp("seat3");
    let name = format!("m{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat(&dir, &name);
    until(120, "the os peer never came up", || probe(run.port, "Vm:os", "link").contains("up"));
    let r = call(run.port, "entity_write", json!({"spec": "os::Process:un1", "prop": "argv", "value": ["uname", "-a"]}));
    assert!(!r.contains("refused"), "{r}");
    let r = call(run.port, "entity_write", json!({"spec": "os::Processes:running", "prop": "members", "value": ["un1"]}));
    assert!(!r.contains("refused"), "{r}");
    // the edit stage of a reactor records what the model wrote this turn in `sedit` (the seat may never see a short program in the running list)
    let r = call(run.port, "entity_write", json!({"spec": "Reactor:t1", "prop": "sedit", "value": ["os::Process:un1"]}));
    assert!(r.starts_with("wrote") || r.starts_with("reactions"), "{r}");
    let want = String::from_utf8(Command::new("uname").arg("-s").output().unwrap().stdout).unwrap().trim().to_string();
    until(60, &format!("Machine:self.os never came: seeded {} members {} seen {} argvs {} cand {} watch {} proc {} {}", read(run.port, "Machine:self", "seeded"), read(run.port, "Machine:self", "members"), read(run.port, "Machine:self", "seen"), read(run.port, "Machine:self", "argvs"), read(run.port, "Machine:self", "cand"), read(run.port, "Machine:self", "watch"), read(run.port, "os::Process:un1", "status"), read(run.port, "os::Process:un1", "output")), || read(run.port, "Machine:self", "os").contains(&want));
    assert!(read(run.port, "Machine:self", "proved_by").contains("os::Process:un1"));
    let banner = read(run.port, "membrane::Banner:admin:main", "text");
    assert!(banner.contains("This machine:") && banner.contains(&want) && banner.contains("os::Process:un1"), "{banner}");
}

/// the help says the peer REFUSES the entity id in `members` (the pinned peer takes keys only): so the help never tells the model to write one, and nothing runs
#[test]
fn the_entity_id_in_the_running_list_is_refused_as_the_help_says() {
    let dir = tmp("seat2");
    let name = format!("p{}x{}", std::process::id() % 100000, common::unique().rsplit('-').next().unwrap());
    let _names = Names(name.clone());
    let run = seat(&dir, &name);
    until(120, "the os peer never came up", || probe(run.port, "Vm:os", "link").contains("up"));
    call(run.port, "entity_write", json!({"spec": "os::Process:k2", "prop": "argv", "value": ["echo", "no"]}));
    let r = call(run.port, "entity_write", json!({"spec": "os::Processes:running", "prop": "members", "value": ["os::Process:k2"]}));
    assert!(r.contains("refused"), "{r}");
    assert!(!read(run.port, "os::Process:k2", "status").contains("exited"), "nothing ran");
}

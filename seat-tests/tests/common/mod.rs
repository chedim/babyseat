//! Deadlines shared by the seat-spawning test files (#1143). A deadline here only bounds a HANG: every wait polls its condition and returns the moment it holds, so a
//! passing test costs the same whatever number is chosen here. The numbers are sized for a machine under heavy load (all cores busy plus a second heavy job: the boot of
//! a seat took 30+ s there, a turn of a fake CLI more than 60 s), not for the idle case. They are TEST deadlines, not product constants.
#![allow(dead_code)]
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// from spawning a seat to the first line of its stdout (the door's address): the boot reads, loads and starts every pack
pub const DOOR_UP: Duration = Duration::from_secs(180);
/// the default deadline of a poll for a condition (a turn done, a row written, a receipt landed)
pub const WAIT: Duration = Duration::from_secs(180);
/// a socket read: one HTTP answer from the seat's door (a route that runs a turn's setup, a command, a query)
pub const IO: Duration = Duration::from_secs(120);

/// poll `f` until it gives Some; `what` names the condition in the panic of a hang
pub fn wait_for<T>(what: &str, deadline: Duration, mut f: impl FnMut() -> Option<T>) -> T {
    let t = std::time::Instant::now();
    loop {
        if let Some(v) = f() { return v; }
        assert!(t.elapsed() < deadline, "timed out after {deadline:?} waiting for {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// A name for a temp directory or file: the clock plus a counter of this process, so two callers never share one, however coarse the clock (macOS ticks in microseconds) and
/// however many threads ask at the same instant. Letters, digits and `-` only.
pub fn unique() -> String {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{nanos}-{}", COUNT.fetch_add(1, Ordering::SeqCst))
}

/// A program of the pinned cliffvm release (bin/<name> of the folder CLIFFVM_DIST names; `scripts/dist/fetch_cliffvm.sh <version> <target> <folder>` makes it). The tests spawn the
/// engine as a process: babyseat does not build it any more (CLIFFVM_VERSION).
pub fn bin(name: &str) -> &'static str {
    let dist = std::env::var("CLIFFVM_DIST").unwrap_or_else(|_| panic!("CLIFFVM_DIST must name the folder of the pinned cliffvm release (scripts/dist/fetch_cliffvm.sh \"$(cat CLIFFVM_VERSION)\" <target> <folder>)"));
    let p = std::path::Path::new(&dist).join("bin").join(name);
    assert!(p.is_file(), "{} is not a file: CLIFFVM_DIST is not a cliffvm release folder", p.display());
    Box::leak(p.to_string_lossy().into_owned().into_boxed_str())
}

/// The folder of the pinned cliffvm crate's source (its `src/`, `packs/`, `tests/`), from the dependency itself: `cargo metadata` names where cargo unpacked it.
pub fn engine_dir() -> &'static std::path::Path {
    static DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let out = std::process::Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
            .args(["metadata", "--format-version", "1", "--manifest-path"]).arg(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).output().expect("cargo metadata");
        assert!(out.status.success(), "cargo metadata failed: {}", String::from_utf8_lossy(&out.stderr));
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        let p = v["packages"].as_array().unwrap().iter().find(|p| p["name"] == "cliffvm").expect("the cliffvm dependency");
        std::path::Path::new(p["manifest_path"].as_str().unwrap()).parent().unwrap().to_path_buf()
    })
}

/// The product's version (babyseat's own: `pyproject.toml`, which `scripts/dist/build.sh` stamps into the dist). Not this package's (`CARGO_PKG_VERSION` is 0.0.0 here: it was the product's when the
/// tests lived in the seat's own crate).
pub fn product_version() -> &'static str {
    static V: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    V.get_or_init(|| {
        let text = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../pyproject.toml")).expect("pyproject.toml");
        text.lines().find_map(|l| l.strip_prefix("version = \"").and_then(|v| v.strip_suffix('"'))).expect("a version in pyproject.toml").to_string()
    })
}

/// The engine's version the product is pinned to (`CLIFFVM_VERSION`): what the program reports.
pub fn engine_version() -> &'static str {
    static V: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    V.get_or_init(|| std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../CLIFFVM_VERSION")).expect("CLIFFVM_VERSION").trim().to_string())
}

/// the packs of the seat's list (membrane/apps/barest.packs) in load order: those of `skip` left out (a test of one pack does not start the packs
/// that talk through it, e.g. `mood` asks the embed queue for its own phrases), those of `add` loaded just before `door_fieldvm` (packs the seat's list does not carry)
#[allow(dead_code)]
pub fn seat_packs(repo: &std::path::Path, add: &[&str], skip: &[&str]) -> Vec<String> {
    let list = std::fs::read_to_string(repo.join("membrane/apps/barest.packs")).unwrap();
    let mut names: Vec<String> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#') && !skip.contains(l)).map(String::from).collect();
    let at = names.iter().position(|n| n == "door_fieldvm").unwrap_or(names.len());
    for (i, a) in add.iter().enumerate() { if !names.iter().any(|n| n == a) { names.insert(at + i, (*a).into()); } }
    names
}

// ---- a seat started with real graphlink peers (the programs of the dist: `graphlink-fs`, `-os`, `-cron`, `-http`, `-sql`) ----
/// A seat (the pack list of barest) with peers declared by the `peers` fact the way the wizard does it, the owner's numbers in the entry. The seat is killed on drop and the regions of its peers are removed.
pub struct PeerSeat { child: std::process::Child, _lines: std::sync::mpsc::Receiver<String>, pub port: u16, names: Vec<String>, pub dir: std::path::PathBuf }
impl Drop for PeerSeat {
    fn drop(&mut self) {
        let _ = self.child.kill(); let _ = self.child.wait();
        for n in &self.names { for part in ["ctl", "sc", "pc"] { let _ = graphlink_shm::remove_region(&format!("/gl-{n}-{part}")); } }
    }
}
/// a name for a peer that no other test shares (the shared-memory regions are named by it)
pub fn peer_name(tag: &str) -> String { format!("{tag}{}x{}", std::process::id() % 100000, unique().rsplit('-').next().unwrap()) }
/// One entry of the `peers` fact: the program `graphlink-<prog>` serving namespace `ns` as peer `name`, `extra` are its own options (`--db`, `--root`, ...). Every number is a number of the owner's; none limits a size.
pub fn peer_decl(prog: &str, name: &str, ns: &str, extra: &[&str]) -> serde_json::Value {
    let mut argv: Vec<String> = vec![bin(&format!("graphlink-{prog}")).into(), "serve".into(), "--peer".into(), name.into(), "--ns".into(), ns.into()];
    argv.extend(extra.iter().map(|s| s.to_string()));
    for a in ["--slots", "256", "--key-cap", "128", "--val-cap", "65536", "--epoch", "1", "--spins", "1000000", "--depth", "32", "--nap-ms", "20", "--die-with-parent", "--queue-bytes", "1048576", "--window", "64", "--stall-s", "600", "--reassembly-bytes", "4194304"] { argv.push(a.into()); }
    serde_json::json!({"name": name, "ns": ns, "ring_bytes": 262144, "slots": 256, "key_cap": 128, "val_cap": 65536, "spins": 1_000_000, "depth": 32,
        "run": {"argv": argv, "restart_wait_s": 1, "max_restarts": 3, "reset_after_s": 60}, "v2": {"queue_bytes": 1048576, "window": 64, "reassembly_bytes": 4194304, "stall_s": 600}})
}
/// start the seat in `dir` with `peers` and `facts` (`name=value` text each); it answers when its door is up
pub fn start_peer_seat(dir: &std::path::Path, peers: Vec<serde_json::Value>, facts: &[String]) -> PeerSeat {
    use std::io::BufRead;
    let r = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap();
    let packs: Vec<String> = seat_packs(&r, &[], &[]).iter().map(|n| r.join(format!("membrane/packs/{n}.c1f")).to_string_lossy().to_string()).collect();
    let names: Vec<String> = peers.iter().map(|p| p["name"].as_str().unwrap().to_string()).collect();
    let mut cmd = std::process::Command::new(bin("cliffvm"));
    cmd.current_dir(dir).arg("run").args(packs).arg(r.join("membrane/apps/barest.c1f")).args(["--store", dir.join("seat.sqlite").to_str().unwrap(), "--port", "0"]);
    cmd.arg("--fact").arg(format!("peers={}", serde_json::Value::Array(peers)));
    for f in facts { cmd.arg("--fact").arg(f); }
    let mut child = cmd.stdout(std::process::Stdio::piped()).stderr(std::fs::File::create(dir.join("err.log")).unwrap()).spawn().unwrap();
    let out = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || for l in std::io::BufReader::new(out).lines().map_while(Result::ok) { if tx.send(l).is_err() { break; } });
    let line = rx.recv_timeout(DOOR_UP).unwrap_or_else(|_| panic!("the door came up: {}", std::fs::read_to_string(dir.join("err.log")).unwrap_or_default()));
    PeerSeat { child, _lines: rx, port: line.rsplit(':').next().unwrap().trim().parse().unwrap(), names, dir: dir.to_path_buf() }
}
impl PeerSeat {
    fn post(&self, body: &str) -> String {
        use std::io::{Read, Write};
        let mut s = std::net::TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        s.set_read_timeout(Some(IO)).unwrap();
        s.write_all(format!("POST /mcp HTTP/1.1\r\nHost: t\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).unwrap();
        let mut out = vec![]; let _ = s.read_to_end(&mut out);
        let text = String::from_utf8_lossy(&out).to_string();
        text.split_once("\r\n\r\n").map(|x| x.1.to_string()).unwrap_or_default()
    }
    /// one MCP tool call; the text of its answer
    pub fn call(&self, tool: &str, args: serde_json::Value) -> String {
        let body = self.post(&serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": args}}).to_string());
        let r: serde_json::Value = serde_json::from_str(&body).unwrap_or_else(|_| panic!("not json: {body}"));
        r["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{r}")).to_string()
    }
    /// a clifflet through `run_cliff`
    pub fn cliff(&self, code: &str) -> String { self.call("run_cliff", serde_json::json!({"code": code})) }
    /// the value of one property, as the door prints it
    pub fn read(&self, spec: &str, prop: &str) -> String { self.cliff(&format!("${{'{spec}'}}['{prop}']")) }
    pub fn write(&self, spec: &str, prop: &str, value: serde_json::Value) -> String { self.call("entity_write", serde_json::json!({"spec": spec, "prop": prop, "value": value})) }
    /// poll until the peer `ns`'s link is up
    pub fn peers_up(&self, vm: &str) { wait_for(&format!("the peer {vm} to come up"), WAIT, || if self.read(&format!("Vm:{vm}"), "link").contains("up") { Some(()) } else { None }); }
}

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
    for a in ["--nap-ms", "20", "--die-with-parent", "--queue-bytes", "1048576", "--window", "64", "--stall-s", "600", "--reassembly-bytes", "4194304"] { argv.push(a.into()); }
    serde_json::json!({"name": name, "ns": ns, "ring_bytes": 262144,
        "run": {"argv": argv, "restart_wait_s": 1, "max_restarts": 3, "reset_after_s": 60}, "v2": {"queue_bytes": 1048576, "window": 64, "reassembly_bytes": 4194304, "stall_s": 600}})
}
/// start the seat in `dir` with `peers` and `facts` (`name=value` text each); it answers when its door is up
pub fn start_peer_seat(dir: &std::path::Path, peers: Vec<serde_json::Value>, facts: &[String]) -> PeerSeat { start_peer_seat_with(dir, peers, facts, &[]) }
/// the same with more apps above the barest one (a folder of the repo, each, the upper layer last)
pub fn start_peer_seat_with(dir: &std::path::Path, peers: Vec<serde_json::Value>, facts: &[String], apps: &[&str]) -> PeerSeat {
    use std::io::BufRead;
    let r = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap();
    let packs: Vec<String> = seat_packs(&r, &[], &[]).iter().map(|n| r.join(format!("membrane/packs/{n}.c1f")).to_string_lossy().to_string()).collect();
    let names: Vec<String> = peers.iter().map(|p| p["name"].as_str().unwrap().to_string()).collect();
    let mut cmd = std::process::Command::new(bin("cliffvm"));
    cmd.current_dir(dir).arg("run").args(packs).arg(r.join("membrane/apps/barest.c1f")).args(apps.iter().map(|a| r.join(a))).args(["--store", dir.join("seat.sqlite").to_str().unwrap(), "--port", "0"]);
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

// ---- the http peer, in process (a `Host` has no peer link: the packs' `http::Fetch:..` entities are made on a peer; here a thread of the test is that peer) ----
/// The graphlink-http peer's part for an in-process `Host`: a request the seat's packs make (`http::Fetch:<handle>:<n>` created with its request props) is carried out on a socket and the response props
/// (`finished`, `status`, `http_status`, `head`, `headers`, `body`, `started`, `ms`; `error` for a failure) are fed back as the peer's graph. No time limit but the request's own `timeout_s` (30 s when it names none,
/// so a test never hangs). Dropped before the host it serves.
#[allow(dead_code)]
pub struct HttpPeer { stop: std::sync::Arc<std::sync::atomic::AtomicBool>, th: Option<std::thread::JoinHandle<()>> }
impl Drop for HttpPeer { fn drop(&mut self) { self.stop.store(true, Ordering::SeqCst); if let Some(t) = self.th.take() { let _ = t.join(); } } }
#[allow(dead_code)]
pub fn http_peer(h: &cliffvm::host::Host) -> HttpPeer {
    h.set_linked("http", true);
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (s2, hp) = (stop.clone(), h as *const cliffvm::host::Host as usize);
    // the host outlives the guard (the guard is declared after it and dropped first), and a `Host` is shared by reference across threads by its own locks
    let th = std::thread::spawn(move || {
        let host: &cliffvm::host::Host = unsafe { &*(hp as *const cliffvm::host::Host) };
        while !s2.load(Ordering::SeqCst) {
            for (id, _prop, val, _writer) in host.take_forwarded(&|ns| ns == "http") {
                let Some(props) = val.get("props").and_then(|p| p.as_object()) else { continue };
                let (id, props) = (id.clone(), props.clone());
                std::thread::spawn(move || { let r = carry_out(&props); let host: &cliffvm::host::Host = unsafe { &*(hp as *const cliffvm::host::Host) }; host.feed_val(&id, cliffvm::fields::LinkVal::Props(r), 1.0); });
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    });
    HttpPeer { stop, th: Some(th) }
}
fn carry_out(p: &serde_json::Map<String, serde_json::Value>) -> serde_json::Map<String, serde_json::Value> {
    use std::io::{Read, Write};
    let t0 = std::time::Instant::now();
    let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
    let mut out = serde_json::Map::new();
    out.insert("started".into(), serde_json::json!(started));
    let fail = |mut out: serde_json::Map<String, serde_json::Value>, why: String| { out.insert("finished".into(), serde_json::json!(true)); out.insert("status".into(), serde_json::json!("error")); out.insert("head".into(), serde_json::json!(why.clone())); out.insert("error".into(), serde_json::json!(why)); out.insert("ms".into(), serde_json::json!(t0.elapsed().as_millis() as u64)); out };
    let url = p.get("url").and_then(|u| u.as_str()).unwrap_or("");
    let Some(rest) = url.strip_prefix("http://") else { return fail(out, format!("not an http url: {url}")) };
    let (hostport, path) = match rest.find('/') { Some(i) => (&rest[..i], &rest[i..]), None => (rest, "/") };
    let wait = Duration::from_secs_f64(p.get("timeout_s").and_then(|t| t.as_f64()).unwrap_or(30.0));
    let addr = { use std::net::ToSocketAddrs; match hostport.to_socket_addrs().ok().and_then(|mut a| a.next()) { Some(a) => a, None => return fail(out, format!("cannot resolve {hostport}")) } };
    let mut s = match std::net::TcpStream::connect_timeout(&addr, wait) { Ok(s) => s, Err(e) => return fail(out, format!("connect {hostport}: {e}")) };
    let _ = s.set_read_timeout(Some(wait)); let _ = s.set_write_timeout(Some(wait));
    let method = p.get("method").and_then(|m| m.as_str()).unwrap_or(if p.get("body").map_or(false, |b| !b.is_null()) { "POST" } else { "GET" });
    let body = match p.get("body") { Some(serde_json::Value::String(b)) => b.clone(), Some(serde_json::Value::Null) | None => String::new(), Some(o) => o.to_string() };
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: {hostport}\r\nConnection: close\r\nContent-Length: {}\r\n", body.len());
    if let Some(hs) = p.get("headers").and_then(|h| h.as_object()) { for (k, v) in hs { req.push_str(&format!("{k}: {}\r\n", v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string()))); } }
    req.push_str("\r\n"); req.push_str(&body);
    if let Err(e) = s.write_all(req.as_bytes()) { return fail(out, format!("write: {e}")); }
    let mut raw = vec![]; let _ = s.read_to_end(&mut raw);
    let text = String::from_utf8_lossy(&raw).to_string();
    let Some((head, mut rbody)) = text.split_once("\r\n\r\n").map(|(a, b)| (a.to_string(), b.to_string())) else { return fail(out, "no answer".into()) };
    let mut lines = head.lines();
    let status_line = lines.next().unwrap_or("").to_string();
    let code: u64 = status_line.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
    let mut headers = serde_json::Map::new();
    for l in lines { if let Some((k, v)) = l.split_once(':') { headers.insert(k.trim().to_lowercase(), serde_json::json!(v.trim())); } }
    if headers.get("transfer-encoding").and_then(|v| v.as_str()) == Some("chunked") {
        let (mut dec, mut r) = (String::new(), rbody.as_str());
        while let Some((n, rest)) = r.split_once("\r\n") { let n = usize::from_str_radix(n.trim(), 16).unwrap_or(0); if n == 0 || rest.len() < n { break; } dec.push_str(&rest[..n]); r = rest[n..].trim_start_matches("\r\n"); }
        rbody = dec;
    }
    out.insert("finished".into(), serde_json::json!(true)); out.insert("status".into(), serde_json::json!("ok")); out.insert("http_status".into(), serde_json::json!(code));
    out.insert("head".into(), serde_json::json!(status_line)); out.insert("headers".into(), serde_json::Value::Object(headers)); out.insert("body".into(), serde_json::json!(rbody));
    out.insert("ms".into(), serde_json::json!(t0.elapsed().as_millis() as u64));
    out
}

/// The same peer for a test that drives `Core` and `Fields` itself (no `Host`): the requests the packs made since the last call are carried out and their answers applied as the peer's graph. -> whether any was made.
#[allow(dead_code)]
pub fn carry_http(c: &mut cliffvm::vm::Core, f: &mut cliffvm::fields::Fields, h: &dyn cliffvm::vm::Host, now: f64) -> bool {
    c.linked.insert("http".to_string());
    let sent = std::mem::take(&mut f.fwd);
    let mut any = false;
    for (id, _prop, val, _by) in sent {
        if !id.starts_with("http::") { continue }
        let Some(props) = val.get("props").and_then(|p| p.as_object()) else { continue };
        let r = carry_out(props);
        let mut s = 1000;
        f.apply_val(c, h, &id, 1.0, cliffvm::fields::LinkVal::Props(r), now, &mut s);
        any = true;
    }
    any
}

/// A `Host` with the http peer beside it (`http_peer`): derefs to the host; the peer is stopped before the host goes.
#[allow(dead_code)]
pub struct PeerHost { _peer: HttpPeer, host: Box<cliffvm::host::Host> }
impl std::ops::Deref for PeerHost { type Target = cliffvm::host::Host; fn deref(&self) -> &cliffvm::host::Host { &self.host } }
#[allow(dead_code)]
pub fn open_with_http(o: cliffvm::host::Options) -> PeerHost {
    let host = Box::new(cliffvm::host::Host::open(o).unwrap());
    let _peer = http_peer(&host);
    PeerHost { _peer, host }
}

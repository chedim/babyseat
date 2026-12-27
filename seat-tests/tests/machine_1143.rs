//! `Machine:self` (docs/machine.md, #1143): a machine-info program the os peer ran and that finished is read in c1f and kept, and the banner says what the seat has.
//! The peer's entities are fed as the peer publishes them (`argv`, `status`, `rc`, `output`, `finished`).
use cliffvm::fields::LinkVal;
use cliffvm::host::{self, Host, Options};
use serde_json::{json, Map, Value as J};
use std::path::PathBuf;

fn repo() -> PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn seat() -> Host {
    let h = Host::open({ let mut o = Options::new(None); o.effects = false; o }).unwrap();
    let r = repo();
    let list = std::fs::read_to_string(r.join("membrane/apps/barest.packs")).unwrap();
    for (i, n) in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).enumerate() {
        h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), i == 0).unwrap();
    }
    h.load_app(&r.join("membrane/apps/barest.c1f"), false).unwrap();
    h.rebuild();
    host::boot_started(&h, &Map::new(), true);
    h.pump();
    h
}
fn feed(h: &Host, id: &str, p: J) { h.feed_val(id, LinkVal::Props(props(p)), 1.0); h.pump(); }
/// the peer runs `argv` under `key`: the Process is created, then its key is in the running ones; later it has exited with `output`
fn run(h: &Host, key: &str, argv: J, output: &str, finished: f64) {
    feed(h, &format!("os::Process:{key}"), json!({"argv": argv, "status": "running", "running": true}));
    feed(h, "os::Processes:running", json!({"members": [key]}));
    feed(h, &format!("os::Process:{key}"), json!({"argv": argv, "status": "exited", "running": false, "rc": 0, "finished": finished, "output": output, "errors": ""}));
    feed(h, "os::Processes:running", json!({"members": []}));
}
const HOSTNAMECTL: &str = " Static hostname: legion\n       Icon name: computer-laptop\n         Chassis: laptop\n    Machine ID: 0123\n Operating System: Ubuntu 22.04.3 LTS\n          Kernel: Linux 6.5.0-44-generic\n    Architecture: x86-64\n Hardware Vendor: LENOVO\n  Hardware Model: Legion 5 15ACH6\n";
const B: &str = "membrane::Banner:admin:main";
fn banner(h: &Host) -> String { h.get(B, "text").as_str().unwrap().to_string() }

#[test]
fn a_machine_info_program_that_finished_is_kept_in_machine_self_and_the_banner_shows_it() {
    let h = seat();
    assert!(!banner(&h).contains("This machine"), "nothing is known yet: {}", banner(&h));
    run(&h, "hn1", json!(["hostnamectl"]), HOSTNAMECTL, 1798300000.0);
    let m = |p: &str| h.get("membrane::Machine:self", p);
    assert_eq!(m("vendor"), json!("LENOVO"), "{:?}", h.get("membrane::Machine:self", "watch"));
    assert_eq!(m("model"), json!("Legion 5 15ACH6"));
    assert_eq!(m("os"), json!("Ubuntu 22.04.3 LTS"));
    assert_eq!(m("kernel"), json!("Linux 6.5.0-44-generic"));
    assert_eq!(m("proved_by"), json!("os::Process:hn1"));
    assert_eq!(m("at"), json!(1798300000.0));
    // a later program adds what it tells and leaves the rest
    run(&h, "mem1", json!(["cat", "/proc/meminfo"]), "MemTotal:       16384000 kB\nMemFree:         100 kB\n", 1798300100.0);
    assert_eq!(m("ram"), json!("16 GB"));
    assert_eq!(m("vendor"), json!("LENOVO"), "what the new program does not tell stays");
    assert_eq!(m("proved_by"), json!("os::Process:mem1"));
    let t = banner(&h);
    assert!(t.contains("This machine: LENOVO Legion 5 15ACH6, Ubuntu 22.04.3 LTS, 16 GB (read by os::Process:mem1 at "), "{t}");
    assert!(!t.contains("not known") && !t.contains("unknown"), "the banner says what it has: {t}");
    // the peer drops the Process: the fact is kept
    feed(&h, "os::Process:hn1", json!({}));
    assert_eq!(m("vendor"), json!("LENOVO"));
}

#[test]
fn a_program_that_is_not_about_the_machine_or_has_not_finished_writes_nothing() {
    let h = seat();
    run(&h, "ls1", json!(["ls", "/"]), "Hardware Vendor: ACME\n", 5.0);
    feed(&h, "os::Process:hn2", json!({"argv": ["hostnamectl"], "status": "running", "running": true}));
    feed(&h, "os::Processes:running", json!({"members": ["hn2"]}));
    feed(&h, "os::Process:hn3", json!({"argv": ["uname", "-a"], "status": "exited", "rc": 1, "finished": 6.0, "output": "Linux x 1 2"}));
    feed(&h, "os::Processes:running", json!({"members": ["hn2", "hn3"]}));
    assert_eq!(h.get("membrane::Machine:self", "vendor"), J::Null);
    assert_eq!(h.get("membrane::Machine:self", "os"), J::Null);
    assert!(!banner(&h).contains("This machine"), "{}", banner(&h));
}

#[test]
fn the_model_may_write_machine_self_and_uname_tells_os_and_kernel() {
    let h = seat();
    h.write("membrane::Machine:self", "vendor", json!("Lenovo"), "person");
    h.pump();
    run(&h, "u1", json!(["uname", "-a"]), "Linux legion 6.5.0-44-generic #44 SMP x86_64 GNU/Linux\n", 7.0);
    assert_eq!(h.get("membrane::Machine:self", "vendor"), json!("Lenovo"), "what the model wrote stays");
    assert_eq!(h.get("membrane::Machine:self", "os"), json!("Linux"));
    assert_eq!(h.get("membrane::Machine:self", "kernel"), json!("6.5.0-44-generic"));
}

/// a short program is listed as running for a moment the seat may never see: the Process the model wrote (`Reactor.sedit`) is known by its id all the same
#[test]
fn a_program_the_model_wrote_is_read_though_the_running_list_never_held_it() {
    let h = seat();
    h.born("Reactor:r", "Reactor", props(json!({"sedit": ["os::Process:w1"]})), "person");
    h.pump();
    feed(&h, "os::Process:w1", json!({"argv": ["hostnamectl"], "status": "exited", "running": false, "rc": 0, "finished": 9.0, "output": HOSTNAMECTL}));
    assert_eq!(h.get("membrane::Machine:self", "vendor"), json!("LENOVO"));
    assert_eq!(h.get("membrane::Machine:self", "proved_by"), json!("os::Process:w1"));
}

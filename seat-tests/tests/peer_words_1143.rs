//! The peers the seat declares say what they offer (docs/phase.md, "The peers are the index"): `Peer:os`, `Peer:fs`, `Peer:http` and `Peer:sql` get their `purpose` and `help` when the seat starts, for each of them the launch fact declares; a peer the fact does not declare gets none.
mod common;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn started(peers: J) -> Host {
    let mut o = Options::new(None); o.effects = false;
    let h = Host::open(o).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    h.load_app(&root.join("membrane/packs/boot.c1f"), true).unwrap();
    for n in ["peer"] { h.load_pack(n, &std::fs::read_to_string(root.join(format!("membrane/packs/{n}.c1f"))).unwrap()).unwrap(); }
    h.rebuild();
    let mut facts = Map::new(); facts.insert("peers".into(), peers);
    cliffvm::host::boot_started(&h, &facts, true);
    h.pump();
    h
}
fn decl(ns: &str) -> J { json!({"name": format!("memo-{ns}"), "ns": ns}) }

#[test]
fn a_declared_peer_says_what_it_offers() {
    let h = started(json!([decl("os"), decl("fs"), decl("http"), decl("sql")]));
    for ns in ["os", "fs", "http", "sql"] {
        let e = format!("Peer:memo-{ns}");
        assert!(h.get(&e, "purpose").as_str().map(|s| !s.is_empty()).unwrap_or(false), "{e} has a purpose: {:?}", h.get(&e, "purpose"));
    }
}

#[test]
fn a_peer_the_fact_does_not_declare_gets_no_words() {
    let h = started(json!([decl("os")]));
    assert!(h.get("Peer:memo-os", "purpose").is_string());
    for ns in ["fs", "http", "sql"] { assert!(h.get(&format!("Peer:memo-{ns}"), "purpose").is_null(), "Peer:memo-{ns} is not declared"); }
}

/// `Peer.help` is the id of the peer's own About entity (`<ns>::About:main`, made by the peer program when it connects): the seat writes it for every peer the launch fact declares (operator, 12-28: "make those entities to be auto-created by peers when they connect")
#[test]
fn a_declared_peer_points_at_its_own_about_entity() {
    let h = started(json!([decl("os"), decl("fs"), json!({"name": "memo-legion-fs", "ns": "legion-fs"}), json!({"name": "solo"})]));
    assert_eq!(h.get("Peer:memo-os", "help"), json!("os::About:main"));
    assert_eq!(h.get("Peer:memo-fs", "help"), json!("fs::About:main"));
    assert_eq!(h.get("Peer:memo-legion-fs", "help"), json!("legion-fs::About:main"), "the namespace is the peer's `ns`, not its name");
    assert_eq!(h.get("Peer:solo", "help"), json!("solo::About:main"), "a peer with no `ns` is its name");
}

/// The os peer's Process names its program by `command` (a list of words, no shell); `argv` is no field of it, so no pack or app writes or names it. Only `wizard.c1f` keeps `argv`: it is the `run` of a peer's entry, the flags the seat starts a peer with, not a Process.
#[test]
fn no_pack_or_app_names_argv_as_a_field_of_a_process() {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() { let p = e.unwrap().path(); if p.is_dir() { walk(&p, out) } else if p.extension().map_or(false, |x| x == "c1f") { out.push(p) } }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../membrane");
    let mut files = Vec::new(); walk(&root.join("packs"), &mut files); walk(&root.join("apps"), &mut files);
    let bad: Vec<String> = files.iter().filter(|p| p.file_name().unwrap() != "wizard.c1f")
        .filter(|p| { let t = std::fs::read_to_string(p).unwrap(); t.contains("argv") && t.contains("Process") }).map(|p| p.strip_prefix(&root).unwrap().display().to_string()).collect();
    assert!(bad.is_empty(), "these still name argv: {bad:?}");
}

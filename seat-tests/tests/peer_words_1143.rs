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
    for (ns, help) in [("os", Some("Help:os")), ("fs", Some("Help:files")), ("http", None), ("sql", Some("Help:sql"))] {
        let e = format!("Peer:memo-{ns}");
        assert!(h.get(&e, "purpose").as_str().map(|s| !s.is_empty()).unwrap_or(false), "{e} has a purpose: {:?}", h.get(&e, "purpose"));
        assert_eq!(h.get(&e, "help"), help.map(|s| json!(s)).unwrap_or(J::Null), "{e} help");
    }
}

#[test]
fn a_peer_the_fact_does_not_declare_gets_no_words() {
    let h = started(json!([decl("os")]));
    assert!(h.get("Peer:memo-os", "purpose").is_string());
    for ns in ["fs", "http", "sql"] { assert!(h.get(&format!("Peer:memo-{ns}"), "purpose").is_null(), "Peer:memo-{ns} is not declared"); }
}

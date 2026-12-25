//! What the staged edit prompt shows of an edited entity is its properties, and for the reactor itself not its own internal ones (`mine` in reactor.c1f): `visits` grows with every entity visited and must not ride in every prompt.
mod common;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }

#[test]
fn the_log_of_an_edit_of_the_reactor_itself_leaves_out_the_reactors_own_record() {
    let store = std::env::temp_dir().join(format!("reactor-slog-{}-{}.sqlite3", std::process::id(), common::unique()));
    let mut o = Options::new(Some(store.to_string_lossy().to_string()));
    o.effects = true;
    let h = Host::open(o).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    h.load_app(&root.join("membrane/packs/boot.c1f"), true).unwrap();
    for n in ["cron", "fs", "peer", "llm_peer", "semtext", "fetch", "mentions", "link", "reactor"] { h.load_pack(n, &std::fs::read_to_string(root.join(format!("membrane/packs/{n}.c1f"))).unwrap()).unwrap(); }
    h.rebuild();
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "visits": [["File:/x", "why", "VISITMARK", ""]], "stack": [{"t": "Reactor:1", "c": ""}],
        "slog": [{"s": "edit", "c": [["Reactor:1", "server", "\"claude\"", ""]], "r": "done", "n": []}]})), "person");
    h.pump();
    let t = h.get("Reactor:1", "slogtext");
    let t = t.as_str().unwrap();
    assert!(t.contains("Reactor:1: "), "the edited entity's properties are listed: {t}");
    assert!(!t.contains("VISITMARK"), "the visit record is the reactor's own: {t}");
}

#[test]
fn the_log_names_the_reactor_without_its_namespace_and_still_leaves_out_its_own_record() {
    let store = std::env::temp_dir().join(format!("reactor-slog-{}-{}.sqlite3", std::process::id(), common::unique()));
    let mut o = Options::new(Some(store.to_string_lossy().to_string()));
    o.effects = true;
    let h = Host::open(o).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    h.load_app(&root.join("membrane/packs/boot.c1f"), true).unwrap();
    for n in ["cron", "fs", "peer", "llm_peer", "semtext", "fetch", "mentions", "link", "reactor"] { h.load_pack(n, &std::fs::read_to_string(root.join(format!("membrane/packs/{n}.c1f"))).unwrap()).unwrap(); }
    h.rebuild();
    h.born("membrane::Reactor:2", "Reactor", props(json!({"server": "claude", "visits": [["File:/x", "why", "VISITMARK", ""]], "stack": [{"t": "membrane::Reactor:2", "c": ""}],
        "slog": [{"s": "edit", "c": [["Reactor:2", "server", "\"claude\"", ""]], "r": "done", "n": []}]})), "person");
    h.pump();
    let t = h.get("membrane::Reactor:2", "slogtext");
    let t = t.as_str().unwrap();
    assert!(!t.contains("VISITMARK"), "the visit record is the reactor's own, whichever way the log names it: {t}");
}

//! A worker never stays silent (docs/reactor.md, "A worker never stays silent"). Its own test file: the probe pack it loads (a note whose lookup is out) must not reach the other reactor tests.
mod common;
use cliffvm::fields::LinkVal;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn host() -> Host {
    let store = std::env::temp_dir().join(format!("reactor-stuck-{}-{}.sqlite3", std::process::id(), common::unique()));
    let mut o = Options::new(Some(store.to_string_lossy().to_string()));
    o.effects = true;
    let h = Host::open(o).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    h.load_app(&root.join("membrane/packs/boot.c1f"), true).unwrap();
    for n in ["cron", "fs", "peer", "llm_peer", "semtext", "fetch", "mentions", "link", "reactor"] { h.load_pack(n, &std::fs::read_to_string(root.join(format!("membrane/packs/{n}.c1f"))).unwrap()).unwrap(); }
    h.rebuild();
    cliffvm::host::boot_started(&h, &Map::new(), true);
    h.pump();
    h
}
fn say(h: &Host, rid: &str, list: J) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!("done")); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!("stop"));
    h.feed_val(&format!("claude::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.feed_val(&format!("claude::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": list.to_string()}))), 1.0);
    h.pump();
}
fn worker(h: &Host) {
    h.born("Reactor:2", "Reactor", props(json!({"server": "claude", "returns": "text", "report_to": "ForkReport:w", "stack": [{"t": "Thing:a", "c": "do it", "x": "", "u": "", "k": "fork"}]})), "person");
    h.pump();
}


/// a worker whose model peer the seat runs (so the lost-question rule is not what ends it), waiting for a lookup of its own (a note whose vectors are still in flight: the embedder is stuck)
fn worker_waiting_on_its_lookup(h: &Host) {
    h.load_pack("probe", "PACK probe 1\nIMPORT mentions 1\nMemory.in_flight getter: this.emb_n == None\n").unwrap();   // the note's own embedding call is out until its `emb_n` is written
    h.rebuild();
    h.born("Peer:claude", "Peer", props(json!({"staged": true, "entry": {"name": "claude", "ns": "claude"}})), "person");
    h.born("Vm:claude", "Vm", props(json!({"link": "up"})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Memory:n1", "Memory", props(json!({"text": "what was asked"})), "person");
    h.pump();
    worker(h);
    h.write("Reactor:2", "snotes", json!(["Memory:n1"]), "person");
    h.pump();
    say(h, "Reactor-2-1", json!([]));
}

/// the 12-26 case: a worker waited on something that never came, nothing was asked of it again, and the chat read `running` for ever
#[test]
fn a_worker_nothing_asks_again_ends_after_120_seconds_with_a_note_that_says_why() {
    let h = host();
    worker_waiting_on_its_lookup(&h);
    assert_eq!(h.get("Reactor:2", "open"), J::Null, "no question is out: it waits for its lookup");
    assert_eq!(h.get("ForkReport:w", "text"), J::Null, "it has not waited long yet");
    h.write("Reactor:2", "asked_at", json!(1.0), "person");
    h.pump();
    let note = h.get("ForkReport:w", "text");
    let note = note.as_str().unwrap_or("");
    assert!(note.starts_with("failed:") && note.contains("Memory:n1") && note.contains("120"), "the note says what it waited for: {note:?}");
}

/// a worker that holds an entity waits for it as long as it takes: that is its job, not a stall
#[test]
fn a_worker_that_holds_something_is_not_ended_by_waiting() {
    let h = host();
    worker_waiting_on_its_lookup(&h);
    h.write("Reactor:2", "held", json!([{"t": "Thing:a", "c": "wait for it"}]), "person");
    h.write("Reactor:2", "asked_at", json!(1.0), "person");
    h.pump();
    assert_eq!(h.get("ForkReport:w", "text"), J::Null, "a hold is not a stall");
}

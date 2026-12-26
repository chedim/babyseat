//! A request never outlives its owner (docs/reactor.md, "A request never outlives its owner"): the rows of a question (`LlmRequest`, `LlmMsg`) leave with the reactor that asked, by every path.
mod common;
use cliffvm::fields::LinkVal;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn host() -> Host {
    let store = std::env::temp_dir().join(format!("llm-retire-{}-{}.sqlite3", std::process::id(), common::unique()));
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
fn worker(h: &Host) {
    h.born("Peer:claude", "Peer", props(json!({"staged": true})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:2", "Reactor", props(json!({"server": "claude", "returns": "text", "report_to": "ForkReport:w", "stack": [{"t": "Thing:a", "c": "do it", "x": "", "u": "", "k": "fork"}]})), "person");
    h.pump();
}
fn rows(h: &Host, rid: &str) -> (bool, bool) {
    (!h.get(&format!("membrane::LlmRequest:{rid}"), "server").is_null(), !h.get(&format!("membrane::LlmMsg:{rid}:0"), "content").is_null())
}
fn say(h: &Host, rid: &str, list: J) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!("done")); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!("stop"));
    h.feed_val(&format!("claude::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.feed_val(&format!("claude::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": list.to_string()}))), 1.0);
    h.pump();
}

#[test]
fn a_worker_retired_by_someone_else_while_its_question_is_out_leaves_no_request_rows() {
    let h = host();
    worker(&h);
    assert_eq!(rows(&h, "Reactor-2-1"), (true, true), "the question is out");
    h.write("Reactor:2", "retire", json!(true), "person");
    h.pump();
    assert_eq!(rows(&h, "Reactor-2-1"), (false, false), "its rows left with it");
}

#[test]
fn a_worker_that_ends_by_its_own_report_leaves_no_request_rows() {
    let h = host();
    worker(&h);
    for (i, st) in [json!([]), json!([]), json!([]), json!([]), json!([]), json!([]), json!([])].iter().enumerate() { say(&h, &format!("Reactor-2-{}", i + 1), st.clone()); }
    let mut rid = 8;
    while h.get("ForkReport:w", "text").is_null() && rid < 20 { say(&h, &format!("Reactor-2-{rid}"), json!([["done", "true"]])); rid += 1; }
    for r in 1..rid { assert_eq!(rows(&h, &format!("Reactor-2-{r}")), (false, false), "the rows of request {r} are gone"); }
}

/// the sweep needs no restart and no timer: a row left by a retired owner is taken when the owner is retired
#[test]
fn an_orphan_row_is_swept_while_the_seat_runs() {
    let h = host();
    worker(&h);
    h.write("Reactor:2", "retire", json!(true), "person");
    h.pump();
    assert_eq!(rows(&h, "Reactor-2-1"), (false, false));
}

//! A FINISHED MODEL REQUEST LEAVES NOTHING (docs/reactor.md, "A finished request is retired"): once the answer of a request has been read, its `LlmRequest`, its `LlmMsg` and its `LlmTool` cells are gone, whatever the answer was (done, error); one in flight is not touched. Every cell of a request is a cell the model peer's bridge holds a slot for.
mod common;
use cliffvm::fields::LinkVal;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn host() -> Host { host_at(&std::env::temp_dir().join(format!("reactor-ask-{}-{}.sqlite3", std::process::id(), common::unique()))) }
fn host_at(store: &std::path::Path) -> Host { host_clock(store, None) }
/// the fake clock of a test: seconds, moved by the test (nothing sleeps)
type Time = std::sync::Arc<std::sync::atomic::AtomicU64>;
fn at_time(h: &Time, t: f64) { h.store(t.to_bits(), std::sync::atomic::Ordering::SeqCst); }
/// the clock moves and the host's tick (every second on the seat) wakes what reads it
fn go(h: &Host, c: &Time, t: f64) { at_time(c, t); h.tick(); h.pump(); }
fn host_timed() -> (Host, Time) {
    let t: Time = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(1000f64.to_bits()));
    let h = host_clock(&std::env::temp_dir().join(format!("reactor-ask-{}-{}.sqlite3", std::process::id(), common::unique())), Some(t.clone()));
    (h, t)
}
fn host_clock(store: &std::path::Path, time: Option<Time>) -> Host {
    let mut o = Options::new(Some(store.to_string_lossy().to_string()));
    o.effects = true;
    if let Some(t) = time { o.clock = Box::new(move || f64::from_bits(t.load(std::sync::atomic::Ordering::SeqCst))); }
    let h = Host::open(o).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    h.load_app(&root.join("membrane/packs/boot.c1f"), true).unwrap();   // the first pack is the trusted one, as on the seat
    for n in ["cron", "fs", "peer", "llm_peer", "semtext", "fetch", "mentions", "link", "reactor"] { h.load_pack(n, &std::fs::read_to_string(root.join(format!("membrane/packs/{n}.c1f"))).unwrap()).unwrap(); }
    h.rebuild();
    h
}
fn feed(h: &Host, rid: &str, state: &str, finish: &str, text: &str, calls: Option<J>) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!(state)); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!(finish));
    if state == "error" { reply.insert("error".into(), json!("it broke")); }
    if let Some(mut c) = calls {
        for one in c.as_array_mut().into_iter().flatten() {
            let goes = one["name"] == "edit" || one["name"] == "examine";
            if let Some(args) = one["arguments"].as_object_mut() { if goes && !args.contains_key("gate") { args.insert("gate".into(), json!("True")); } }
        }
        reply.insert("tool_calls".into(), c);
    }
    h.feed_val(&format!("claude::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.pump();   // the engine reads the chunk once the reply says there is one: the peer's answer comes after that read (a value nobody asked for is not taken)
    h.feed_val(&format!("claude::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": text}))), 1.0);
    h.pump();
}

fn reactor(h: &Host) {
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "settings": {"max_new": 7}, "stack": [{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a thing"}]})), "person");
    h.pump();
}
fn staged_bottom(h: &Host) {
    h.born("Peer:claude", "Peer", props(json!({"staged": true})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "returns": "text"})), "person");
    h.pump();
}
fn cells(h: &Host, rid: &str) -> Vec<String> {
    let mut v = vec![format!("membrane::LlmRequest:{rid}"), format!("membrane::LlmMsg:{rid}:s"), format!("membrane::LlmMsg:{rid}:0")];
    v.extend((0..8).map(|i| format!("membrane::LlmTool:{rid}:{i}")));
    v.into_iter().filter(|c| h.exists(c)).collect()
}
#[test]
fn a_request_in_flight_keeps_its_cells_in_the_eight_tool_loop_and_the_staged_mode() {
    let h = host(); reactor(&h);
    assert!(cells(&h, "Reactor-1-1").len() > 3, "in flight: {:?}", cells(&h, "Reactor-1-1"));
    let h = host(); staged_bottom(&h);
    assert!(cells(&h, "Reactor-1-1").len() >= 3, "in flight: {:?}", cells(&h, "Reactor-1-1"));
}
#[test]
fn an_error_answer_leaves_no_cell_of_its_request_in_the_eight_tool_loop() {
    let h = host(); reactor(&h);
    feed(&h, "Reactor-1-1", "error", "", "", None);
    assert_eq!(cells(&h, "Reactor-1-1"), Vec::<String>::new());
}
#[test]
fn a_done_answer_leaves_no_cell_of_its_request_in_the_eight_tool_loop() {
    let h = host(); reactor(&h);
    ret_slots(&h, "Reactor-1-1", json!({"n": 2}));
    assert_eq!(cells(&h, "Reactor-1-1"), Vec::<String>::new());
}
#[test]
fn an_answer_in_words_leaves_no_cell_of_its_request_in_the_eight_tool_loop() {
    let h = host(); reactor(&h);
    feed(&h, "Reactor-1-1", "done", "stop", "I will do it", None);
    assert_eq!(cells(&h, "Reactor-1-1"), Vec::<String>::new());
}
#[test]
fn an_error_answer_leaves_no_cell_of_its_request_in_the_staged_mode() {
    let h = host(); staged_bottom(&h);
    feed(&h, "Reactor-1-1", "error", "", "", None);
    assert_eq!(cells(&h, "Reactor-1-1"), Vec::<String>::new());
}
#[test]
fn a_done_answer_leaves_no_cell_of_its_request_in_the_staged_mode() {
    let h = host(); staged_bottom(&h);
    feed(&h, "Reactor-1-1", "done", "stop", "[]", None);
    assert_eq!(cells(&h, "Reactor-1-1"), Vec::<String>::new());
}
fn ret_slots(h: &Host, rid: &str, slots: J) { feed(h, rid, "done", "tool_calls", "", Some(json!([{"name": "return", "arguments": {"value": slots, "why": "t"}}]))); }

// ---- nothing is written to a peer that is not there: a cell the peer never takes is a cell its bridge holds for ever (the table of 8192 slots filled on 2026-12-25) ----
fn peer_gone(h: &Host, staged: bool) {
    h.born("Peer:claude", "Peer", props(json!({"staged": staged, "entry": {"name": "claude", "ns": "claude"}})), "person");
    h.born("Vm:claude", "Vm", props(json!({"link": "gone"})), "person");
    h.pump();
}
#[test]
fn the_eight_tool_loop_writes_no_request_to_a_model_peer_that_is_not_linked_and_asks_when_it_is() {
    let h = host(); peer_gone(&h, false); reactor(&h);
    assert_eq!(cells(&h, "Reactor-1-1"), Vec::<String>::new(), "a peer that is gone is not asked");
    h.write("Vm:claude", "link", json!("up"), "person");
    assert!(h.exists("membrane::LlmRequest:Reactor-1-1"), "asked when it is back");
}
#[test]
fn the_staged_mode_writes_no_request_to_a_model_peer_that_is_not_linked_and_asks_when_it_is() {
    let h = host(); peer_gone(&h, true); staged_bottom_noborn(&h);
    assert_eq!(cells(&h, "Reactor-1-1"), Vec::<String>::new(), "a peer that is gone is not asked");
    h.write("Vm:claude", "link", json!("up"), "person");
    assert!(h.exists("membrane::LlmRequest:Reactor-1-1"), "asked when it is back");
}
fn staged_bottom_noborn(h: &Host) {
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "returns": "text"})), "person");
    h.pump();
}

//! `phase` (#1143, docs/phase.md): a class that takes a case, is asked ONE model call with its own page, applies the answer and checks the step. The model is FAKE: its replies are fed
//! through `LinkVal` the way `mind_1143.rs` does it; no inference runs. The clock is a fake one (nothing sleeps).
mod common;
use cliffvm::fields::LinkVal;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn pack(n: &str) -> String { std::fs::read_to_string(repo().join(format!("membrane/packs/{n}.c1f"))).unwrap_or_else(|e| panic!("{n}.c1f: {e}")) }
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
type Time = Arc<AtomicU64>;
const T0: f64 = 1_800_000_000.0;
const CHAT: &str = "membrane::Chat:main";

/// a phase written the way the model would write it: it takes the case about `Box:1`, shows its own page, writes the answer into the count and checks the price
const FIXBOX: &str = "IMPORT phase 1\nIMPORT shop 1\nFixBox.when getter: ${this.hand}['kind'] == 'error' and ${this.hand}['target'] == 'Box:1'\nFixBox.page getter: 'Box:1 cannot price: its count n is 0. Answer with the count, a number, and nothing else.'\nFixBox.answer on-setter fixbox-apply:\n  WHEN this.answer != None:\n    Box:1.n = num(strip(str(this.answer['text'])))\nFixBox.done getter:\n  WHEN this.answer == None: None\n  ELSE WHEN ${'Box:1'}['price'] is Num: True\n  ELSE: Error('fixbox: Box:1 still has no price after the answer')\n";

/// a seat of the packs the slice reads and writes, started the real way, with a chat that has a model
fn world() -> (Host, Time) {
    let c: Time = Arc::new(AtomicU64::new(T0.to_bits()));
    let cc = c.clone();
    let store = std::env::temp_dir().join(format!("phase-{}-{}.sqlite3", std::process::id(), common::unique()));
    let mut o = Options::new(Some(store.to_string_lossy().to_string()));
    o.effects = true;
    o.clock = Box::new(move || f64::from_bits(cc.load(Ordering::SeqCst)));
    let h = Host::open(o).unwrap();
    h.load_app(&repo().join("membrane/packs/boot.c1f"), true).unwrap();
    for n in ["entity", "fs", "edit", "fetch", "sql", "store", "door", "door_tools", "semtext", "mentions", "router", "chat", "llm", "cron", "time", "peer", "llm_peer", "phase", "mind"] {
        h.load_pack(n, &pack(n)).unwrap_or_else(|e| panic!("pack {n}: {e}"));
    }
    h.load_pack("shop", "PACK shop 1\nPROP Lamp.power: number\nBox.price getter: 100 / this.n\nBox.other getter: 7\n").unwrap();
    h.rebuild();
    h.born(CHAT, "Chat", props(json!({"name": "main", "server": "claude", "settings": {"max_new": 7}})), "person");
    h.pump();
    cliffvm::host::boot_started(&h, &Map::new(), true);
    h.pump();
    (h, c)
}
fn feed(h: &Host, rid: &str, state: &str, finish: &str, text: &str, calls: Option<J>) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!(state)); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!(finish));
    if let Some(c) = calls { reply.insert("tool_calls".into(), c); }
    h.feed_val(&format!("claude::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.pump();
    h.feed_val(&format!("claude::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": text}))), 1.0);
    h.pump();
}
/// the fake model answers with words only (a phase's answer is a text)
fn prose(h: &Host, rid: &str, text: &str) { feed(h, rid, "done", "stop", text, None); }
/// the fake model answers with tool calls
fn answer(h: &Host, rid: &str, cs: Vec<(&str, J)>) {
    let calls: Vec<J> = cs.into_iter().map(|(n, a)| json!({"name": n, "arguments": a})).collect();
    feed(h, rid, "done", "tool_calls", "", Some(J::Array(calls)));
}
fn failing_box(h: &Host, id: &str) { h.born(id, "Box", props(json!({"n": 0})), "person"); h.pump(); }
/// the entity of a phase: class `Phase`, and a model's class in front when it has one
fn phase_entity(h: &Host, id: &str, class: Option<&str>) {
    h.born(id, "Phase", props(json!({})), "person");
    if let Some(c) = class { h.write(id, "parents", json!([format!("cls:{c}"), "cls:phase"]), "person"); }
    h.pump();
}
fn shown(h: &Host, n: u32) -> String { h.get(&format!("membrane::LlmMsg:mind-{n}:0"), "content").as_str().unwrap_or("").to_string() }
fn open_of(h: &Host) -> J { h.get("Mind:main", "open") }

#[test]
fn a_phase_that_holds_takes_the_case_and_the_model_is_asked_with_its_page() {
    let (h, _c) = world();
    h.load_pack("fixbox", &format!("PACK fixbox 1\n{FIXBOX}")).unwrap();
    phase_entity(&h, "Phase:fixbox", Some("fixbox"));
    failing_box(&h, "Box:1");
    assert_eq!(open_of(&h), json!("mind-1"), "one request is out");
    let s = shown(&h, 1);
    assert!(s.contains("Box:1 cannot price: its count n is 0"), "the model is shown the phase's page: {s}");
    assert!(!s.contains("needs you"), "and not the plain case page: {s}");
    assert_eq!(h.get("Mind:main", "phase"), json!("Phase:fixbox"), "the phase that took it");
    assert_eq!(h.get("Case:e-Box-1-price", "open"), json!(true));
}

#[test]
fn the_answer_goes_through_apply_and_done_closes_the_step() {
    let (h, _c) = world();
    h.load_pack("fixbox", &format!("PACK fixbox 1\n{FIXBOX}")).unwrap();
    phase_entity(&h, "Phase:fixbox", Some("fixbox"));
    failing_box(&h, "Box:1");
    assert!(h.get("Phase:fixbox", "done").is_null(), "no answer yet: not done");
    prose(&h, "mind-1", "5");
    assert_eq!(h.get("Box:1", "n"), json!(5), "apply wrote the answer into the count");
    assert_eq!(h.get("Box:1", "price"), json!(20.0));
    assert_eq!(h.get("Phase:fixbox", "done"), json!(true), "the check holds");
    assert_eq!(h.get("Case:e-Box-1-price", "open"), json!(false), "the case closed because the property stopped failing");
    assert_eq!(open_of(&h), J::Null);
}

#[test]
fn a_done_that_falls_through_opens_a_case_for_the_phase() {
    let (h, _c) = world();
    h.load_pack("fixbox", &format!("PACK fixbox 1\n{FIXBOX}")).unwrap();
    phase_entity(&h, "Phase:fixbox", Some("fixbox"));
    failing_box(&h, "Box:1");
    prose(&h, "mind-1", "0");
    assert_eq!(h.get("Box:1", "price").is_null(), true, "the answer did not fix the box");
    let case = "Case:e-Phase-fixbox-done";
    assert_eq!(h.get(case, "kind"), json!("error"), "the phase's own failure is a case");
    assert_eq!(h.get(case, "target"), json!("Phase:fixbox"));
    assert!(h.get(case, "reason").as_str().unwrap_or("").contains("fixbox: Box:1 still has no price"), "{:?}", h.get(case, "reason"));
    assert_eq!(h.get(case, "open"), json!(true));
}

#[test]
fn a_subclass_made_by_define_overrides_only_page_and_apply_and_runs() {
    let (h, _c) = world();
    phase_entity(&h, "Phase:fixbox", None);
    failing_box(&h, "Box:1");
    assert_eq!(open_of(&h), json!("mind-1"));
    assert!(shown(&h, 1).contains("Box:1 needs you"), "no phase takes it yet: the plain page: {}", shown(&h, 1));
    answer(&h, "mind-1", vec![("define", json!({"class": "FixBox", "text": FIXBOX, "adopt": ["Phase:fixbox"]}))]);
    assert_eq!(h.get("Made:FixBox", "adopters"), json!(["Phase:fixbox"]));
    assert_eq!(h.get("Phase:fixbox", "parents"), json!(["cls:fixbox", "cls:phase"]), "the model's class in front, the base behind it");
    assert_eq!(open_of(&h), json!("mind-2"), "the same kind of case is asked again, now by the phase");
    let s = shown(&h, 2);
    assert!(s.contains("Box:1 cannot price: its count n is 0"), "the phase's page: {s}");
    prose(&h, "mind-2", "4");
    assert_eq!(h.get("Box:1", "price"), json!(25.0), "the phase's apply ran");
    assert_eq!(h.get("Phase:fixbox", "done"), json!(true));
    assert_eq!(h.get("Case:e-Box-1-price", "open"), json!(false));
}

#[test]
fn a_phase_that_does_not_hold_is_not_asked() {
    let (h, _c) = world();
    h.load_pack("fixbox", &format!("PACK fixbox 1\n{FIXBOX}")).unwrap();
    phase_entity(&h, "Phase:fixbox", Some("fixbox"));
    failing_box(&h, "Box:2");
    assert_eq!(open_of(&h), json!("mind-1"));
    let s = shown(&h, 1);
    assert!(s.contains("Box:2 needs you"), "the plain page, the phase does not take Box:2: {s}");
    assert!(!s.contains("cannot price"), "{s}");
    assert!(h.get("Mind:main", "phase").is_null(), "no phase took it");
}

#[test]
fn a_phase_whose_when_fails_does_not_stop_the_mind_from_asking() {
    let (h, _c) = world();
    h.load_pack("badphase", "PACK badphase 1\nIMPORT phase 1\nBadPhase.when getter: 1 / 0\n").unwrap();
    phase_entity(&h, "Phase:bad", Some("badphase"));
    failing_box(&h, "Box:1");
    assert_eq!(open_of(&h), json!("mind-1"), "the broken phase is a case of its own and the model is asked about it");
    assert!(shown(&h, 1).contains("Phase:bad needs you"), "{}", shown(&h, 1));
    prose(&h, "mind-1", "I looked.");
    assert_eq!(open_of(&h), json!("mind-2"), "the next case is asked: the broken phase does not stop the mind");
    assert!(shown(&h, 2).contains("Box:1 needs you"), "with the plain page: {}", shown(&h, 2));
}

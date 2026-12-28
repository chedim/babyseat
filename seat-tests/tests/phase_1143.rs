//! `phase` (#1143, docs/phase.md): a class the model writes that extends `Phase`: its getters are what the model is shown, its setters the slots it writes, every entity of it is ONE model call, and making an entity of a class
//! calls that phase. The model is FAKE: its replies are fed through `LinkVal` as `reactor_ask_1143.rs` does it; no inference runs. The clock is a fake one (nothing sleeps).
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
    h.load_pack("shop", "PACK shop 1\nPROP Lamp.power: number\nPROP Box.n: number\nBox.price getter: 100 / this.n\nBox.other getter: 7\n").unwrap();
    h.rebuild();
    h.born(CHAT, "Chat", props(json!({"name": "main", "server": "claude", "settings": {"max_new": 7}})), "person");
    h.pump();
    cliffvm::host::boot_started(&h, &Map::new(), true);
    h.pump();
    (h, c)
}
fn at_time(c: &Time, t: f64) { c.store(t.to_bits(), Ordering::SeqCst); }
fn go(h: &Host, c: &Time, t: f64) { at_time(c, t); h.tick(); h.pump(); }
fn feed(h: &Host, rid: &str, state: &str, text: Option<String>) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!(state)); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!("stop"));
    if state == "error" { reply.insert("error".into(), json!("it broke")); }
    h.feed_val(&format!("claude::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.pump();
    h.feed_val(&format!("claude::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": text.clone().unwrap_or_default()}))), 1.0);
    h.pump();
}
/// the fake model returns the values of the slots, one JSON object: [(slot, value)]
fn answer(h: &Host, rid: &str, cs: Vec<(&str, J)>) {
    let obj: Map<String, J> = cs.into_iter().map(|(n, v)| (n.to_string(), v)).collect();
    feed(h, rid, "done", Some(J::Object(obj).to_string()));
}
fn req(rid: &str) -> String { format!("membrane::LlmRequest:{rid}") }
fn shown(h: &Host, rid: &str) -> String { h.get(&format!("membrane::LlmMsg:{rid}:0"), "content").as_str().unwrap_or("").to_string() }
fn system(h: &Host, rid: &str) -> String { h.get(&format!("membrane::LlmMsg:{rid}:s"), "content").as_str().unwrap_or("").to_string() }
fn tool_names(h: &Host, rid: &str) -> Vec<String> {
    (0..8).filter_map(|i| { let id = format!("membrane::LlmTool:{rid}:{i}"); if h.exists(&id) { h.get(&id, "spec")["function"]["name"].as_str().map(|s| s.to_string()) } else { None } }).collect()
}
fn failing_box(h: &Host, id: &str) { h.born(id, "Box", props(json!({"n": 0})), "person"); h.pump(); }
/// an invocation of a class the model wrote: the entity is of the class `Phase` with the model's class in front of it, and the constructor's arguments in `args`
fn invoke(h: &Host, id: &str, class: &str, args: J) {
    h.born(id, "Phase", props(json!({"args": args})), "person");
    h.write(id, "parents", json!([format!("cls:{}", class.to_lowercase()), "cls:phase"]), "person");
    h.pump();
}

/// a phase written the way the model writes it: it shows the box and its count, the slot `n` is the count, the class's setter on it writes the count of the box, `done` checks the price
const FIXBOX: &str = "PACK fixbox 1\nIMPORT phase 1\nIMPORT shop 1\nPROP FixBox.n: number\n\
FixBox.box getter: ${this.args['box']}['n']\n\
FixBox.price getter: ${this.args['box']}['price']\n\
FixBox.n on-setter fixbox-apply:\n  WHEN this.n != None:\n    (this.args['box']).n = this.n\n\
FixBox.done getter:\n  WHEN this.n == None: None\n  ELSE WHEN ${this.args['box']}['price'] is Num: True\n  ELSE: Error('fixbox: the box still has no price after the answer')\n";

#[test]
fn a_getter_lists_the_slots_and_types_of_a_class_so_the_page_can_say_what_the_model_may_set() {
    let (h, _c) = world();
    h.load_pack("probe", "PACK probe 1\nPROP Fix.n: number\nPROP Fix.note: text\nFix.n on-setter fix-n:\n  ALWAYS:\n    this.a = True\nFix.note on-setter fix-note:\n  ALWAYS:\n    this.b = True\nFix.slots getter: [s['prop'] for s in meta(this.eid)['setters']]\nFix.types getter: meta(this.eid)['types']\n").unwrap();
    h.rebuild();
    h.born("Fix:1", "Fix", props(json!({})), "person");
    h.pump();
    assert_eq!(h.get("Fix:1", "slots"), json!(["n", "note"]));
    assert_eq!(h.get("Fix:1", "types"), json!([{"prop": "n", "type": "number"}, {"prop": "note", "type": "text"}]));
}

#[test]
fn one_getter_reads_a_whole_class_and_a_snapshot_taken_at_the_ask_says_what_moved_since() {
    let (h, _c) = world();
    h.load_pack("probe2", "PACK probe2 1\nPROP Item.v: number\nWatch.page getter: [[x.eid, x.v] for x in instances('Item')]\nWatch.moved getter: [[x.eid, [s[1] for s in (this.seen or []) if s[0] == x.eid], x.v] for x in instances('Item') if len([s for s in (this.seen or []) if s[0] == x.eid and s[1] == x.v]) == 0]\nWatch.ask on-setter watch-ask:\n  WHEN this.ask != None:\n    this.seen = [[x.eid, x.v] for x in instances('Item')]\n").unwrap();
    h.rebuild();
    h.born("Watch:1", "Watch", props(json!({})), "person");
    h.born("Item:a", "Item", props(json!({"v": 1})), "person");
    h.born("Item:b", "Item", props(json!({"v": 2})), "person");
    h.pump();
    assert_eq!(h.get("Watch:1", "page"), json!([["Item:a", 1], ["Item:b", 2]]), "the whole class in one getter");
    h.write("Watch:1", "ask", json!(1), "person"); h.pump();
    assert_eq!(h.get("Watch:1", "moved"), json!([]), "nothing moved since the ask");
    h.write("Item:a", "v", json!(5), "person");
    h.born("Item:c", "Item", props(json!({"v": 9})), "person");
    h.pump();
    assert_eq!(h.get("Watch:1", "moved"), json!([["Item:a", [1], 5], ["Item:c", [], 9]]), "a changed value shows old and new, a new entity shows none, an unchanged one is not listed");
}

#[test]
fn an_invocation_is_asked_once_with_its_page_and_one_tool_per_slot() {
    let (h, _c) = world();
    h.load_pack("fixbox", FIXBOX).unwrap();
    h.rebuild();
    failing_box(&h, "Box:1");
    invoke(&h, "FixBox:1", "FixBox", json!({"box": "Box:1"}));
    assert_eq!(h.get("FixBox:1", "state"), json!("asking"));
    let rid = "ph-FixBox-1";
    assert!(h.exists(&req(rid)), "one request is out");
    let s = shown(&h, rid);
    assert!(s.contains("PHASE fixbox") && s.contains("IN") && s.contains("OUT"), "the page: {s}");
    assert!(s.contains("box = 0"), "what the class's getters see is the IN: {s}");
    assert!(s.contains("n (number)"), "the slot and its type are the OUT: {s}");
    assert!(!s.contains("hand ") && !s.contains("slots ") && !s.contains("state "), "the base's own getters are not shown: {s}");
    assert!(tool_names(&h, rid).is_empty(), "the request carries no tool at all: the answer is the function's return value");
    assert!(shown(&h, rid).contains("n"), "the page lists the OUT slot");
    assert!(system(&h, rid).len() < 400, "the system text is short: {} chars", system(&h, rid).len());
}

#[test]
fn the_answer_writes_the_slot_and_the_setter_of_the_class_runs_and_done_closes_the_step() {
    let (h, _c) = world();
    h.load_pack("fixbox", FIXBOX).unwrap();
    h.rebuild();
    failing_box(&h, "Box:1");
    invoke(&h, "FixBox:1", "FixBox", json!({"box": "Box:1"}));
    assert!(h.get("FixBox:1", "done").is_null(), "no answer yet: not done");
    answer(&h, "ph-FixBox-1", vec![("n", json!(5))]);
    assert_eq!(h.get("Box:1", "n"), json!(5), "the class's setter on the slot ran: it wrote the count of the box");
    assert_eq!(h.get("Box:1", "price"), json!(20.0));
    assert_eq!(h.get("FixBox:1", "state"), json!("answered"));
    assert_eq!(h.get("FixBox:1", "done"), json!(true), "the check holds");
    assert!(!h.exists(&req("ph-FixBox-1")), "the request is retired");
    assert!(h.exists("FixBox:1"), "the invocation stays as the record of the run");
}

#[test]
fn a_done_that_falls_through_is_an_error_of_the_phase_and_opens_a_case() {
    let (h, _c) = world();
    h.load_pack("fixbox", FIXBOX).unwrap();
    h.rebuild();
    failing_box(&h, "Box:1");
    invoke(&h, "FixBox:1", "FixBox", json!({"box": "Box:1"}));
    answer(&h, "ph-FixBox-1", vec![("n", json!(0))]);
    assert!(h.get("Box:1", "price").is_null(), "the answer did not fix the box");
    let case = "Case:e-FixBox-1-done";
    assert_eq!(h.get(case, "kind"), json!("error"), "the phase's own failure is a case: it is in the pile");
    assert!(h.get(case, "reason").as_str().unwrap_or("").contains("fixbox: the box still has no price"), "{:?}", h.get(case, "reason"));
}

#[test]
fn a_value_of_the_wrong_type_is_refused_by_the_slot_and_a_call_of_no_slot_is_kept() {
    let (h, _c) = world();
    h.load_pack("fixbox", FIXBOX).unwrap();
    h.rebuild();
    failing_box(&h, "Box:1");
    invoke(&h, "FixBox:1", "FixBox", json!({"box": "Box:1"}));
    answer(&h, "ph-FixBox-1", vec![("n", json!("five")), ("zzz", json!(1))]);
    assert_eq!(h.get("Box:1", "n"), json!(0), "the box is as it was");
    assert!(h.get("FixBox:1", "refused").is_string(), "the slot refused the text: {:?}", h.get("FixBox:1", "refused"));
    assert_eq!(h.get("FixBox:1", "bad"), json!(["zzz"]), "a call that names no slot is kept");
    assert!(h.get("FixBox:1", "done").is_null(), "the step did not work");
}

#[test]
fn an_ask_whose_request_is_gone_is_lost_and_the_invocation_is_asked_again_by_its_factory() {
    let (h, c) = world();
    h.load_pack("echo", "PACK echo 1\nIMPORT phase 1\nPROP Echo.said: text\nPROP Echo.keys: list of text\nPROP Echo.heard_it: bool\nEcho.said on-setter echo-said:\n  WHEN this.said != None:\n    this.heard_it = True\nEcho.heard getter: str(this.args['k'])\nEcho.situations getter: [{'key': k, 'args': {'k': k}} for k in (this.keys or [])] if this.factory == True else []\n").unwrap();
    h.rebuild();
    h.born("Phase:echo", "Phase", props(json!({"factory": true, "kname": "Echo"})), "person");
    h.write("Phase:echo", "parents", json!(["cls:echo", "cls:phase"]), "person");
    h.write("Phase:echo", "keys", json!(["a"]), "person");
    h.pump();
    assert_eq!(h.get("Phase:Echo:a", "state"), json!("asking"), "the factory made the invocation and it was asked");
    h.write(&req("ph-Phase-Echo-a"), "retire", json!(true), "person");   // the seat restarted: its reply died with it
    go(&h, &c, T0 + 5.0);
    assert!(h.exists(&req("ph-Phase-Echo-a")), "a new request is out");
    assert_eq!(h.get("Phase:Echo:a", "state"), json!("asking"), "the situation is asked again, nothing waits for the dead request");
}

#[test]
fn a_factory_makes_one_invocation_for_each_situation_and_never_twice() {
    let (h, _c) = world();
    h.load_pack("echo", "PACK echo 1\nIMPORT phase 1\nPROP Echo.said: text\nPROP Echo.keys: list of text\nPROP Echo.heard_it: bool\nEcho.said on-setter echo-said:\n  WHEN this.said != None:\n    this.heard_it = True\nEcho.heard getter: str(this.args['k'])\nEcho.situations getter: [{'key': k, 'args': {'k': k}} for k in (this.keys or [])] if this.factory == True else []\n").unwrap();
    h.rebuild();
    h.born("Phase:echo", "Phase", props(json!({"factory": true, "kname": "Echo"})), "person");
    h.write("Phase:echo", "parents", json!(["cls:echo", "cls:phase"]), "person");
    h.write("Phase:echo", "keys", json!(["a", "b"]), "person");
    h.pump();
    assert_eq!(h.get("Phase:Echo:a", "parents"), json!(["cls:echo", "cls:phase"]), "the model's class in front, the base behind");
    assert!(shown(&h, "ph-Phase-Echo-a").contains("heard = a"), "the constructor's arguments are in the first page: {}", shown(&h, "ph-Phase-Echo-a"));
    assert!(h.exists("Phase:Echo:b"));
    answer(&h, "ph-Phase-Echo-a", vec![("said", json!("hi"))]);
    assert_eq!(h.get("Phase:Echo:a", "state"), json!("answered"));
    assert!(!h.exists(&req("ph-Phase-Echo-a")), "an answered invocation is not asked again");
    h.write("Phase:echo", "keys", json!(["a", "b", "c"]), "person"); h.pump();
    assert!(h.exists("Phase:Echo:c") && h.exists(&req("ph-Phase-Echo-c")), "only the new situation is made and asked");
    assert!(!h.exists(&req("ph-Phase-Echo-a")), "the first is not made again");
}

#[test]
fn a_setter_that_makes_an_entity_of_another_class_calls_that_phase() {
    let (h, _c) = world();
    h.load_pack("pair", "PACK pair 1\nIMPORT phase 1\nPROP Look.found: text\nPROP Speak.said: text\nPROP Speak.args: object\nPROP Speak.ok: bool\n\
Look.seen getter: str(this.args['q'])\n\
Look.found on-setter look-hand-on:\n  WHEN this.found != None:\n    ('Speak:' + this.args['q']) = Speak(args: {'text': this.found})\n    ('Speak:' + this.args['q']).parents = ['cls:speak', 'cls:phase']\n\
Speak.said on-setter speak-said:\n  WHEN this.said != None:\n    this.ok = True\nSpeak.told getter: str(this.args['text'])\n").unwrap();
    h.rebuild();
    invoke(&h, "Look:u", "Look", json!({"q": "u"}));
    assert!(!h.exists("Speak:u"), "nothing is called yet");
    answer(&h, "ph-Look-u", vec![("found", json!("Linux chegion"))]);
    assert!(h.exists("Speak:u"), "the setter of the first phase made an entity of the next class: that is the call");
    assert_eq!(h.get("Speak:u", "parents"), json!(["cls:speak", "cls:phase"]));
    assert!(shown(&h, "ph-Speak-u").contains("told = Linux chegion"), "the next phase is asked with what was handed on: {}", shown(&h, "ph-Speak-u"));
}

#[test]
fn an_ask_out_to_a_model_the_chat_has_left_is_lost_and_asked_again_of_the_new_one() {
    let (h, c) = world();
    h.load_pack("echo", "PACK echo 1\nIMPORT phase 1\nPROP Echo.said: text\nPROP Echo.keys: list of text\nPROP Echo.heard_it: bool\nEcho.said on-setter echo-said:\n  WHEN this.said != None:\n    this.heard_it = True\nEcho.heard getter: str(this.args['k'])\nEcho.situations getter: [{'key': k, 'args': {'k': k}} for k in (this.keys or [])] if this.factory == True else []\n").unwrap();
    h.rebuild();
    h.born("Phase:echo", "Phase", props(json!({"factory": true, "kname": "Echo"})), "person");
    h.write("Phase:echo", "parents", json!(["cls:echo", "cls:phase"]), "person");
    h.write("Phase:echo", "keys", json!(["a"]), "person");
    h.pump();
    assert_eq!(h.get(&req("ph-Phase-Echo-a"), "server"), json!("claude"));
    h.write(CHAT, "server", json!("other"), "person");
    go(&h, &c, T0 + 2.0);
    assert_eq!(h.get(&req("ph-Phase-Echo-a"), "server"), json!("other"), "the request now out is to the model the chat has");
}

#[test]
fn no_tool_is_offered_and_the_system_text_names_none() {
    let (h, _c) = world();
    h.load_pack("fixbox", FIXBOX).unwrap();
    h.rebuild();
    failing_box(&h, "Box:1");
    invoke(&h, "FixBox:1", "FixBox", json!({"box": "Box:1"}));
    assert!(h.exists(&req("ph-FixBox-1")), "a request is out, so the check below looks at something");
    assert!(tool_names(&h, "ph-FixBox-1").is_empty(), "the request carries no tool at all");
    assert!(shown(&h, "ph-FixBox-1").contains("n"), "the slot is listed in the page");
    let sys = system(&h, "ph-FixBox-1");
    for old in ["define(", "query(", "run(", "say(", "seven tools"] { assert!(!sys.contains(old), "{old} left in the system text: {sys}"); }
}

/// the example of `Help:phase` (a ```c1f block with `-- given`/`-- write`/`-- reads` lines, as `help_1143` runs them) loads on the packs of this seat and reads as the page says: the page is the model's only lesson on writing a phase
#[test]
fn the_example_of_help_phase_loads_and_reads_as_the_page_says() {
    let text = std::fs::read_to_string(repo().join("membrane/apps/barest.c1f/help/phase.md")).unwrap();
    let body: String = text.split("```c1f\n").nth(1).expect("a c1f block").split("```").next().unwrap().to_string();
    let (h, _c) = world();
    h.load_pack("fixprice", &body).unwrap_or_else(|e| panic!("the example does not load: {e}"));
    h.rebuild();
    for l in body.lines() {
        if let Some(r) = l.strip_prefix("-- given ") {
            let (eid, p) = r.split_once(' ').unwrap();
            h.born(eid, eid.split(':').next().unwrap(), serde_json::from_str::<J>(p).unwrap().as_object().unwrap().clone(), "person");
            h.pump();
        } else if let Some(r) = l.strip_prefix("-- write ") {
            let (t, v) = r.split_once(" = ").unwrap();
            let (e, p) = t.rsplit_once('.').unwrap();
            h.write(e, p, serde_json::from_str(v).unwrap(), "person");
            h.pump();
        } else if let Some(r) = l.strip_prefix("-- reads ") {
            let (t, v) = r.split_once(" = ").unwrap();
            let (e, p) = t.rsplit_once('.').unwrap();
            assert_eq!(h.get(e, p), serde_json::from_str::<J>(v).unwrap(), "{t}");
        }
    }
    // and the factory of the example makes a run for an entity whose price fails
    failing_box(&h, "Box:1");
    assert_eq!(h.get("Phase:FixPrice:Box-1", "state"), json!("asking"), "the example's situations getter covers an entity whose price fails");
    assert!(h.get("Phase:fixprice", "state").is_string(), "the factory is there");
}


/// the model cannot do the step with its slots: it RAISES with a reason (`{"error": "<why>"}`): no slot is written, `could` is an Error with those words and the failure is a case in the pile, so the default watcher can rewrite the phase (operator, 12-27: "respond by writing a reasoned Error")
#[test]
fn a_reply_that_raises_writes_no_slot_and_fails_the_step_with_the_reason_of_the_model() {
    let (h, _c) = world();
    h.load_pack("fixbox", FIXBOX).unwrap();
    h.rebuild();
    failing_box(&h, "Box:1");
    invoke(&h, "FixBox:1", "FixBox", json!({"box": "Box:1"}));
    feed(&h, "ph-FixBox-1", "done", Some(json!({"error": "nothing here makes a process"}).to_string()));
    assert!(h.get("FixBox:1", "n").is_null(), "a raise writes no slot");
    let case = "Case:e-FixBox-1-could";
    assert_eq!(h.get(case, "kind"), json!("error"), "the raise is a failure in the pile");
    assert!(h.get(case, "reason").as_str().unwrap_or("").contains("nothing here makes a process"), "the model's own words are the reason: {:?}", h.get(case, "reason"));
}

#[test]
fn the_instructions_tell_the_model_how_to_raise() {
    let (h, _c) = world();
    h.load_pack("fixbox", FIXBOX).unwrap();
    h.rebuild();
    failing_box(&h, "Box:1");
    invoke(&h, "FixBox:1", "FixBox", json!({"box": "Box:1"}));
    assert!(system(&h, "ph-FixBox-1").contains("error"), "the system text names the raise: {}", system(&h, "ph-FixBox-1"));
    let help = std::fs::read_to_string(format!("{}/../membrane/apps/barest.c1f/help/phase.md", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(help.contains("{\"error\""), "Help:phase says how to raise");
}

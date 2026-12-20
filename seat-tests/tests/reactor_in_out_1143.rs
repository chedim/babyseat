//! The Reactor class (docs/reactor.md): the prompt shows the target's getters as IN and the slots its setters fill as OUT. The spec harness does not build the class members `meta` reads, so this runs on a host.
mod common;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn host() -> Host {
    let n = common::unique();
    let mut o = Options::new(Some(std::env::temp_dir().join(format!("reactor-{}-{n}.sqlite3", std::process::id())).to_string_lossy().to_string()));
    o.effects = true;
    let h = Host::open(o).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for n in ["boot", "cron", "fs", "llm_peer", "semtext", "fetch", "mentions", "reactor"] { h.load_pack(n, &std::fs::read_to_string(root.join(format!("membrane/packs/{n}.c1f"))).unwrap()).unwrap(); }
    h.rebuild();
    h
}
fn prompt(h: &Host) -> String { h.get("Reactor:1", "prompt").as_str().unwrap_or("").to_string() }

#[test]
fn the_prompt_shows_getters_as_in_and_setter_slots_as_out_with_their_values() {
    let h = host();
    h.born("Cron:a", "Cron", props(json!({"schedule": "@every 5m", "enabled": true})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"stack": [{"t": "Cron:a", "c": ""}]})), "person");
    h.pump();
    let p = prompt(&h);
    assert!(p.contains("\nIN\nCron:a.next = ") && p.contains("Cron:a.last = ") && p.contains("Cron:a.text = ") && !p.contains("Cron:a.every_s"), "the getters nothing else reads and the text are shown, not the ~30 rows behind them: {p}");
    assert!(p.contains("\nOUT\nCron:a.schedule"), "{p}");
    assert!(p.contains("\nSET\n") && p.contains("Cron:a.enabled = True"), "{p}");
}

#[test]
fn the_reactors_own_machinery_is_not_shown_when_the_target_is_the_reactor() {
    let h = host();
    h.born("Reactor:1", "Reactor", props(json!({})), "person");
    h.pump();
    assert_eq!((h.get("Reactor:1", "ins"), h.get("Reactor:1", "outs")), (json!([]), json!([])));
}

/// the model's answer: a `return` of `slots`
fn reply(h: &Host, id: u32, slots: serde_json::Value) {
    h.write("Reactor:1", "reply", json!({"id": id, "text": "", "calls": [{"name": "return", "arguments": {"value": slots, "why": "t"}}]}), "person");
    h.pump();
}
fn target(h: &Host, t: &str) {
    h.write("Reactor:1", "stack", json!([{"t": t, "c": "a pack"}]), "person");
    h.pump();
}

#[test]
fn a_reply_to_a_pack_target_loads_its_text_and_a_refused_text_comes_back_as_its_error() {
    let h = host();
    h.born("Reactor:1", "Reactor", props(json!({})), "person");
    h.born("Pack:mine", "Pack", props(json!({})), "person");
    target(&h, "Pack:mine");
    reply(&h, 1, json!({"text": "PACK mine 1\nMine.hello getter: 'hi'"}));
    assert_eq!(h.get("Pack:mine", "loaded"), json!(true));
    target(&h, "Pack:mine");
    h.write("Reactor:1", "turn_at", json!(1), "person");
    h.pump();
    reply(&h, 2, json!({"text": "PACK mine 1\nMine.hello getter: ("}));
    let e = h.get("Pack:mine", "error");
    assert!(e.as_str().map_or(false, |s| !s.is_empty()), "{e:?}");
    target(&h, "Pack:mine");
    assert!(prompt(&h).contains("\nCHANGED") && prompt(&h).contains("None -> pack mine"), "{}", prompt(&h));
}

#[test]
fn a_pack_target_shows_the_c1f_help_and_another_target_does_not() {
    let h = host();
    h.born("Help:c1f", "Help", props(json!({"text": "HOW TO WRITE C1F"})), "person");
    h.born("Pack:mine", "Pack", props(json!({})), "person");
    h.born("Reactor:1", "Reactor", props(json!({})), "person");
    target(&h, "Pack:mine");
    assert!(prompt(&h).contains("\nHELP HOW TO WRITE C1F"), "{}", prompt(&h));
    target(&h, "Reactor:1");
    assert!(!prompt(&h).contains("HELP"), "{}", prompt(&h));
}

#[test]
fn the_owners_fields_are_not_shown_to_the_model_when_the_target_is_the_reactor() {
    let h = host();
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "settings": {"max_new": 7}, "mood": "calm"})), "person");
    h.pump();
    let p = prompt(&h);
    assert!(p.contains("mood") && !p.contains("max_new") && !p.contains("claude"), "{p}");
}

#[test]
fn a_disabled_field_does_not_exist_for_the_reactor_not_shown_not_set_and_a_change_of_it_asks_nothing() {
    let h = host();
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "settings": {"max_new": 7}, "mood": "calm", "last": "m1", "disabled": ["last"]})), "person");
    h.pump();
    assert!(prompt(&h).contains("mood") && !prompt(&h).contains("last"), "{}", prompt(&h));
    let open = h.get("Reactor:1", "open");
    h.write("Reactor:1", "last", json!("m2"), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "shown"), h.get("Reactor:1", "sent"), "nothing that counts changed");
    assert_eq!(h.get("Reactor:1", "open"), open);
    h.write("Reactor:1", "reply", json!({"id": "Reactor-1-1", "text": "", "calls": [{"name": "return", "arguments": {"value": {"last": "forged", "mood": "sad"}, "why": "t"}}]}), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "last"), json!("m2"), "a disabled field is not set");
    assert_eq!(h.get("Reactor:1", "mood"), json!("calm"), "a return that names one is an error and applies nothing");
    assert!(h.get("Reactor:1", "flaw").as_str().unwrap().contains("has no slot `last`"), "{}", h.get("Reactor:1", "flaw"));
}

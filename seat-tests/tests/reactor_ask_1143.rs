//! The Reactor asks the model through the model peers (docs/reactor.md, "Where it runs"): an `LlmMsg` and an `LlmRequest` when what the model is shown changes, the answer of the request is the reply.
mod common;
use cliffvm::fields::LinkVal;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn host() -> Host {
    let n = common::unique();
    let mut o = Options::new(Some(std::env::temp_dir().join(format!("reactor-ask-{}-{n}.sqlite3", std::process::id())).to_string_lossy().to_string()));
    o.effects = false;
    let h = Host::open(o).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for n in ["boot", "cron", "llm_peer", "reactor"] { h.load_pack(n, &std::fs::read_to_string(root.join(format!("membrane/packs/{n}.c1f"))).unwrap()).unwrap(); }
    h.rebuild();
    h
}
fn reactor(h: &Host) {
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "settings": {"max_new": 7}, "stack": [{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a thing"}]})), "person");
    h.pump();
}
fn answer_calls(h: &Host, rid: &str, text: &str, calls: J) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!("done")); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!("tool_calls")); reply.insert("tool_calls".into(), calls);
    h.feed_val(&format!("claude::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.feed_val(&format!("claude::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": text}))), 1.0);
    h.pump();
}

fn answer(h: &Host, rid: &str, state: &str, text: &str) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!(state)); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!("stop"));
    if state == "error" { reply.insert("error".into(), json!("it broke")); }
    h.feed_val(&format!("claude::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.feed_val(&format!("claude::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": text}))), 1.0);
    h.pump();
}

#[test]
fn a_change_of_what_the_model_is_shown_writes_a_request_with_the_prompt_and_keeps_it_open() {
    let h = host();
    reactor(&h);
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-1"));
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-1", "server"), json!("claude"));
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-1", "settings"), json!({"max_new": 7}), "the owner's settings go on the request");
    let p = h.get("Reactor:1", "prompt");
    assert_eq!(h.get("membrane::LlmMsg:Reactor-1-1:0", "content"), p);
    assert_eq!(h.get("membrane::LlmMsg:Reactor-1-1:0", "role"), json!("user"));
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-1"), "nothing more is asked while a request is open");
}

#[test]
fn the_owners_instruction_goes_first_as_a_system_message_and_is_retired_with_the_round() {
    let h = host();
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "how": "Reply with a JSON list of [slot, value].", "stack": [{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a thing"}]})), "person");
    h.pump();
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-1", "messages"), json!(["membrane::LlmMsg:Reactor-1-1:s", "membrane::LlmMsg:Reactor-1-1:0"]));
    assert_eq!((h.get("membrane::LlmMsg:Reactor-1-1:s", "role"), h.get("membrane::LlmMsg:Reactor-1-1:s", "content")), (json!("system"), json!("Reply with a JSON list of [slot, value].")));
    answer(&h, "Reactor-1-1", "done", r#"[["n", 5]]"#);
    assert!(!h.exists("membrane::LlmMsg:Reactor-1-1:s"), "the instruction of the round is retired too");
}

#[test]
fn the_answer_is_applied_the_request_retired_and_the_pop_asks_about_the_reactor_itself() {
    let h = host();
    reactor(&h);
    answer(&h, "Reactor-1-1", "done", r#"[["n", 5]]"#);
    assert_eq!(h.get("Thing:a", "n"), json!(5));
    assert!(!h.exists("membrane::LlmRequest:Reactor-1-1") && !h.exists("membrane::LlmMsg:Reactor-1-1:0"), "the round's nodes are retired");
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "the applied reply popped the frame: what the model is shown changed, so it is asked again");
    let c = h.get("membrane::LlmMsg:Reactor-1-2:0", "content");
    assert!(c.as_str().map_or(false, |c| c.contains("TARGET Reactor:1")), "{c:?}");
}

#[test]
fn an_error_answer_is_not_a_reply_and_the_request_stays_open() {
    let h = host();
    reactor(&h);
    answer(&h, "Reactor-1-1", "error", "");
    assert_eq!(h.get("Thing:a", "n"), json!(1));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-1"));
    assert!(h.exists("membrane::LlmRequest:Reactor-1-1"));
}

#[test]
fn an_entity_that_carries_the_class_asks_again_when_its_values_change_even_if_its_own_class_has_a_getter_of_a_reactor_name() {
    let h = host();
    h.load_pack("room", "PACK room 1\nRoom.view getter: 'same'\n").unwrap();
    h.rebuild();
    h.born("Room:a", "Room", props(json!({"parents": ["cls:room", "cls:reactor"], "server": "claude", "mood": "calm"})), "person");
    h.pump();
    assert_eq!(h.get("Room:a", "open"), json!("Room-a-1"));
    answer(&h, "Room-a-1", "done", "[]");
    assert_eq!(h.get("Room:a", "open"), J::Null, "an empty reply: nothing more is asked while nothing changed");
    h.write("Room:a", "mood", json!("angry"), "person");
    h.pump();
    assert_eq!(h.get("Room:a", "open"), json!("Room-a-2"), "a stored value changed: the model is asked again");
}

#[test]
fn the_ask_offers_edit_as_a_tool_and_a_call_of_it_pushes_a_frame_after_the_pop() {
    let h = host();
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Thing:b", "Thing", props(json!({"n": 2})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "stack": [{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a"}]})), "person");
    h.pump();
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-1", "tools"), json!(["membrane::LlmTool:Reactor-1-1:0"]));
    assert_eq!(h.get("membrane::LlmTool:Reactor-1-1:0", "spec")["function"]["name"], json!("edit"));
    answer_calls(&h, "Reactor-1-1", "", json!([{"name": "edit", "arguments": {"target": "Thing:b", "context": "look at b"}}]));
    assert_eq!(h.get("Reactor:1", "stack"), json!([{"t": "Reactor:1", "c": ""}, {"t": "Thing:b", "c": "look at b"}]));
    assert!(!h.exists("membrane::LlmTool:Reactor-1-1:0"), "the tool node is retired with the round");
}

#[test]
fn a_call_with_its_arguments_as_json_text_and_a_call_of_another_name() {
    let h = host();
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "stack": [{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a"}]})), "person");
    h.pump();
    answer_calls(&h, "Reactor-1-1", "", json!([{"name": "other", "arguments": "{}"}, {"name": "edit", "arguments": "{\"target\": \"Thing:c\", \"context\": \"c\"}"}]));
    assert_eq!(h.get("Reactor:1", "stack"), json!([{"t": "Reactor:1", "c": ""}, {"t": "Thing:c", "c": "c"}]));
}

#[test]
fn an_answer_that_is_not_a_list_of_pairs_applies_nothing_and_closes_the_round() {
    let h = host();
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "stack": [{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a"}]})), "person");
    h.pump();
    answer(&h, "Reactor-1-1", "done", r#"{"pairs": [["n", 9]]}"#);
    assert_eq!(h.get("Thing:a", "n"), json!(1), "nothing was applied");
    assert!(!h.exists("membrane::LlmRequest:Reactor-1-1"), "the round is closed");
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "the pop asks about the reactor itself");
    assert_eq!(h.get("Reactor:1", "stack"), json!([{"t": "Reactor:1", "c": ""}]), "the frame popped");
}

#[test]
fn a_property_that_appears_after_the_first_ask_is_a_change_and_asks_again() {
    let h = host();
    h.load_pack("room", "PACK room 1\nRoom.kind getter: 'room'\n").unwrap();
    h.rebuild();
    h.born("Room:a", "Room", props(json!({"parents": ["cls:room", "cls:reactor"], "server": "claude"})), "person");
    h.pump();
    assert_eq!(h.get("Room:a", "open"), json!("Room-a-1"));
    answer(&h, "Room-a-1", "done", "[]");
    assert_eq!(h.get("Room:a", "open"), J::Null);
    h.write("Room:a", "last", json!("m1"), "person");
    h.pump();
    assert_eq!(h.get("Room:a", "values"), json!([["last", "m1"]]), "the new property is shown");
    assert_eq!(h.get("Room:a", "open"), json!("Room-a-2"), "and the model is asked again");
}

#[test]
fn the_engines_refused_note_is_not_shown_and_does_not_ask_again() {
    let h = host();
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "mood": "calm"})), "person");
    h.pump();
    answer(&h, "Reactor-1-1", "done", "[]");
    let n = h.get("Reactor:1", "n");
    h.write("Reactor:1", "refused", json!("loop: something was refused"), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "n"), n, "a refused note is not a change the model is asked about");
    assert!(!h.get("Reactor:1", "prompt").as_str().unwrap().contains("something was refused"));
}

#[test]
fn an_unusable_answer_is_told_to_the_model_on_the_next_ask_and_the_line_goes_with_the_next_applied_answer() {
    let h = host();
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "stack": [{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a"}]})), "person");
    h.pump();
    answer(&h, "Reactor-1-1", "done", r#"[["n", 9]"#);
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "asked again");
    let p = h.get("Reactor:1", "prompt");
    assert!(p.as_str().unwrap().contains("YOUR LAST ANSWER COULD NOT BE USED (it must be a list of [slot, value] pairs or a call of edit to a different entity): [[\"n\", 9]"), "{p}");
    answer(&h, "Reactor-1-2", "done", "[]");
    assert!(!h.get("Reactor:1", "prompt").as_str().unwrap().contains("COULD NOT BE USED"), "told once");
}

#[test]
fn an_empty_answer_and_a_list_of_pairs_are_usable_and_say_nothing_is_wrong() {
    let h = host();
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "stack": [{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a"}]})), "person");
    h.pump();
    answer(&h, "Reactor-1-1", "done", r#"[["n", 9]]"#);
    assert_eq!(h.get("Thing:a", "n"), json!(9));
    assert!(!h.get("Reactor:1", "prompt").as_str().unwrap().contains("COULD NOT BE USED"));
}

#[test]
fn a_call_of_edit_on_the_target_itself_pushes_nothing_and_is_told_to_the_model() {
    let h = host();
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "stack": [{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a"}]})), "person");
    h.pump();
    answer_calls(&h, "Reactor-1-1", "<function=edit>x</function>", json!([{"name": "edit", "arguments": {"target": "Thing:a", "context": "again"}}]));
    assert_eq!(h.get("Reactor:1", "stack"), json!([{"t": "Reactor:1", "c": ""}]), "popped, nothing pushed");
    assert!(h.get("Reactor:1", "prompt").as_str().unwrap().contains("COULD NOT BE USED"), "the model is told");
}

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
    for n in ["boot", "cron", "fs", "llm_peer", "reactor"] { h.load_pack(n, &std::fs::read_to_string(root.join(format!("membrane/packs/{n}.c1f"))).unwrap()).unwrap(); }
    h.rebuild();
    h
}
fn reactor(h: &Host) {
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "settings": {"max_new": 7}, "stack": [{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a thing"}]})), "person");
    h.pump();
}
fn feed(h: &Host, rid: &str, state: &str, finish: &str, text: &str, calls: Option<J>) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!(state)); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!(finish));
    if state == "error" { reply.insert("error".into(), json!("it broke")); }
    if let Some(c) = calls { reply.insert("tool_calls".into(), c); }
    h.feed_val(&format!("claude::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.feed_val(&format!("claude::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": text}))), 1.0);
    h.pump();
}
/// the model answers with a call
fn call(h: &Host, rid: &str, name: &str, arguments: J) { feed(h, rid, "done", "tool_calls", "", Some(json!([{"name": name, "arguments": arguments}]))); }
fn ret(h: &Host, rid: &str, slots: J, report: &str) { call(h, rid, "return", json!({"slots": slots, "report": report})); }
/// the model answers with words and no call
fn prose(h: &Host, rid: &str, text: &str) { feed(h, rid, "done", "stop", text, None); }

/// the targets of the stack, bottom first
fn tops(h: &Host) -> Vec<String> { h.get("Reactor:1", "stack").as_array().unwrap().iter().map(|f| f["t"].as_str().unwrap().to_string()).collect() }

fn two_frames(h: &Host) {
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "stack": [{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a"}]})), "person");
    h.pump();
}

#[test]
fn a_change_of_what_the_model_is_shown_writes_a_request_with_the_prompt_the_two_tools_and_keeps_it_open() {
    let h = host();
    reactor(&h);
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-1"));
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-1", "server"), json!("claude"));
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-1", "settings"), json!({"max_new": 7}), "the owner's settings go on the request");
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-1", "tools"), json!(["membrane::LlmTool:Reactor-1-1:0", "membrane::LlmTool:Reactor-1-1:1"]));
    assert_eq!(h.get("membrane::LlmTool:Reactor-1-1:0", "spec")["function"]["name"], json!("edit"));
    assert_eq!(h.get("membrane::LlmTool:Reactor-1-1:1", "spec")["function"]["name"], json!("return"));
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
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "how": "Finish with return.", "stack": [{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a thing"}]})), "person");
    h.pump();
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-1", "messages"), json!(["membrane::LlmMsg:Reactor-1-1:s", "membrane::LlmMsg:Reactor-1-1:0"]));
    assert_eq!((h.get("membrane::LlmMsg:Reactor-1-1:s", "role"), h.get("membrane::LlmMsg:Reactor-1-1:s", "content")), (json!("system"), json!("Finish with return.")));
    ret(&h, "Reactor-1-1", json!({"n": 5}), "ok");
    assert!(!h.exists("membrane::LlmMsg:Reactor-1-1:s"), "the instruction of the round is retired too");
}

#[test]
fn return_sets_the_slots_pops_and_retires_the_round_and_the_pop_asks_about_the_frame_below() {
    let h = host();
    reactor(&h);
    ret(&h, "Reactor-1-1", json!({"n": 5}), "set n");
    assert_eq!(h.get("Thing:a", "n"), json!(5));
    for n in ["membrane::LlmRequest:Reactor-1-1", "membrane::LlmMsg:Reactor-1-1:0", "membrane::LlmTool:Reactor-1-1:0", "membrane::LlmTool:Reactor-1-1:1"] { assert!(!h.exists(n), "{n} is retired"); }
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "the frame popped: what the model is shown changed, so it is asked again");
    let c = h.get("membrane::LlmMsg:Reactor-1-2:0", "content");
    assert!(c.as_str().map_or(false, |c| c.contains("TARGET Reactor:1")), "{c:?}");
}

#[test]
fn a_return_is_the_tool_result_of_the_edit_call_that_went_there() {
    let h = host();
    two_frames(&h);
    h.born("Thing:b", "Thing", props(json!({"n": 2})), "person");
    call(&h, "Reactor-1-1", "edit", json!({"target": "Thing:b", "context": "look at b"}));
    assert_eq!(tops(&h), ["Reactor:1", "Thing:a", "Thing:b"]);
    let stack = h.get("Reactor:1", "stack");
    assert_eq!(stack[1]["m"][0]["role"], json!("assistant"), "the caller keeps its call");
    assert_eq!(stack[1]["m"][0]["tool_calls"][0]["function"]["name"], json!("edit"));
    assert_eq!(stack[1]["m"][0]["tool_calls"][0]["function"]["arguments"], json!({"target": "Thing:b", "context": "look at b"}));
    ret(&h, "Reactor-1-2", json!({}), "b is two");
    assert_eq!(tops(&h), ["Reactor:1", "Thing:a"], "the callee popped");
    assert_eq!(h.get("Reactor:1", "stack")[1]["m"][1], json!({"role": "tool", "content": "b is two"}), "its report is the result of the call");
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-3"), "the caller is asked again");
    let ids = h.get("membrane::LlmRequest:Reactor-1-3", "messages");
    let roles: Vec<J> = ids.as_array().unwrap().iter().map(|m| h.get(m.as_str().unwrap(), "role")).collect();
    assert_eq!(roles, [json!("user"), json!("assistant"), json!("tool")], "the prompt, then the frame's own conversation");
    let last = ids.as_array().unwrap()[2].as_str().unwrap();
    assert_eq!(h.get(last, "content"), json!("b is two"));
    assert!(h.get(ids.as_array().unwrap()[0].as_str().unwrap(), "content").as_str().unwrap().contains("TARGET Thing:a"));
    ret(&h, "Reactor-1-3", json!({}), "done");
    for m in ids.as_array().unwrap() { assert!(!h.exists(m.as_str().unwrap()), "the round's messages are retired"); }
}

#[test]
fn the_report_of_the_bottom_frame_is_the_entitys_report() {
    let h = host();
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "mood": "calm"})), "person");
    h.pump();
    ret(&h, "Reactor-1-1", json!({}), "hello person");
    assert_eq!(h.get("Reactor:1", "report"), json!({"id": "Reactor-1-1", "text": "hello person"}));
    h.write("Reactor:1", "mood", json!("tense"), "person");
    h.pump();
    ret(&h, "Reactor-1-2", json!({}), "hello person");
    assert_eq!(h.get("Reactor:1", "report"), json!({"id": "Reactor-1-2", "text": "hello person"}), "two equal texts are two reports");
    h.write("Reactor:1", "mood", json!("angry"), "person");
    h.pump();
    ret(&h, "Reactor-1-3", json!({}), "");
    assert_eq!(h.get("Reactor:1", "report")["id"], json!("Reactor-1-2"), "an empty report is no report");
}

#[test]
fn an_error_answer_is_not_a_reply_and_the_request_stays_open() {
    let h = host();
    reactor(&h);
    feed(&h, "Reactor-1-1", "error", "stop", "", None);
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
    ret(&h, "Room-a-1", json!({}), "");
    assert_eq!(h.get("Room:a", "open"), J::Null, "nothing more is asked while nothing changed");
    h.write("Room:a", "mood", json!("angry"), "person");
    h.pump();
    assert_eq!(h.get("Room:a", "open"), json!("Room-a-2"), "a stored value changed: the model is asked again");
}

#[test]
fn edit_pushes_a_frame_on_top_and_leaves_the_caller_below() {
    let h = host();
    two_frames(&h);
    h.born("Thing:b", "Thing", props(json!({"n": 2})), "person");
    call(&h, "Reactor-1-1", "edit", json!({"target": "Thing:b", "context": "look at b"}));
    assert_eq!(tops(&h), ["Reactor:1", "Thing:a", "Thing:b"]);
    assert_eq!(h.get("Reactor:1", "stack")[2]["c"], json!("look at b"));
    assert!(!h.exists("membrane::LlmTool:Reactor-1-1:0") && !h.exists("membrane::LlmTool:Reactor-1-1:1"), "the tool nodes are retired with the round");
}

#[test]
fn arguments_may_be_json_text_and_only_the_first_call_of_edit_or_return_counts() {
    let h = host();
    two_frames(&h);
    feed(&h, "Reactor-1-1", "done", "tool_calls", "", Some(json!([
        {"name": "other", "arguments": "{}"},
        {"name": "edit", "arguments": "{\"target\": \"Thing:c\", \"context\": \"c\"}"},
        {"name": "return", "arguments": {"slots": {"n": 9}, "report": "x"}}])));
    assert_eq!(tops(&h), ["Reactor:1", "Thing:a", "Thing:c"]);
    assert_eq!(h.get("Thing:a", "n"), json!(1), "the later return was not run");
}

#[test]
fn words_with_no_call_apply_nothing_pop_nothing_and_are_told_to_the_model_once() {
    let h = host();
    two_frames(&h);
    prose(&h, "Reactor-1-1", "I'm ready to help.");
    assert_eq!(tops(&h), ["Reactor:1", "Thing:a"], "nothing popped");
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "asked again");
    let p = h.get("Reactor:1", "prompt");
    assert!(p.as_str().unwrap().contains("YOUR LAST ANSWER COULD NOT BE USED (call return(slots, report) to finish, or edit(target, context) to go to a different entity): I'm ready to help."), "{p}");
    ret(&h, "Reactor-1-2", json!({}), "done");
    assert!(!h.get("Reactor:1", "prompt").as_str().unwrap().contains("COULD NOT BE USED"), "told once");
}

#[test]
fn an_answer_with_nothing_in_it_is_unusable_too() {
    let h = host();
    two_frames(&h);
    prose(&h, "Reactor-1-1", "");
    assert!(h.get("Reactor:1", "prompt").as_str().unwrap().contains("COULD NOT BE USED"));
    assert_eq!(tops(&h), ["Reactor:1", "Thing:a"]);
}

#[test]
fn a_call_of_edit_on_the_target_itself_pushes_nothing_and_is_told_to_the_model() {
    let h = host();
    two_frames(&h);
    call(&h, "Reactor-1-1", "edit", json!({"target": "Thing:a", "context": "again"}));
    assert_eq!(tops(&h), ["Reactor:1", "Thing:a"]);
    assert!(h.get("Reactor:1", "prompt").as_str().unwrap().contains("COULD NOT BE USED"), "the model is told");
}

#[test]
fn a_property_that_appears_after_the_first_ask_is_a_change_and_asks_again() {
    let h = host();
    h.load_pack("room", "PACK room 1\nRoom.kind getter: 'room'\n").unwrap();
    h.rebuild();
    h.born("Room:a", "Room", props(json!({"parents": ["cls:room", "cls:reactor"], "server": "claude"})), "person");
    h.pump();
    assert_eq!(h.get("Room:a", "open"), json!("Room-a-1"));
    ret(&h, "Room-a-1", json!({}), "");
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
    ret(&h, "Reactor-1-1", json!({}), "");
    let n = h.get("Reactor:1", "n");
    h.write("Reactor:1", "refused", json!("loop: something was refused"), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "n"), n, "a refused note is not a change the model is asked about");
    assert!(!h.get("Reactor:1", "prompt").as_str().unwrap().contains("something was refused"));
}

#[test]
fn a_return_sets_only_slots_the_target_has_and_a_new_name_is_not_made() {
    let h = host();
    reactor(&h);
    call(&h, "Reactor-1-1", "return", json!({"slots": {"n": 5, "cmd": {"id": "c1", "text": "uname -a"}}, "report": ""}));
    assert_eq!(h.get("Thing:a", "n"), json!(5), "a slot it has is set");
    assert!(h.get("Thing:a", "cmd").is_null(), "a name it does not have is not made");
}

#[test]
fn a_usable_answer_that_only_clears_the_told_line_asks_nothing_more() {
    let h = host();
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "settings": {"max_new": 7}, "mood": "calm"})), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-1"));
    feed(&h, "Reactor-1-1", "done", "stop", "I have nothing to do.", None);
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "the unusable answer is told to the model");
    ret(&h, "Reactor-1-2", json!({}), "");
    assert!(h.get("Reactor:1", "flaw").is_null(), "the told-line is cleared");
    assert!(h.get("Reactor:1", "open").is_null(), "and nothing is asked again: {}", h.get("Reactor:1", "open"));
}

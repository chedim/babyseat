//! The staged mode of the Reactor (docs/reactor.md, "Small models: the staged mode"): a peer entity with `staged` set is asked one small question at a time, in a fixed order, and answers
//! with a list of argument lists. A fake model answers each stage here.
mod common;
use cliffvm::fields::LinkVal;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn host() -> Host {
    let store = std::env::temp_dir().join(format!("reactor-staged-{}-{}.sqlite3", std::process::id(), common::unique()));
    let mut o = Options::new(Some(store.to_string_lossy().to_string()));
    o.effects = true;
    let h = Host::open(o).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    h.load_app(&root.join("membrane/packs/boot.c1f"), true).unwrap();
    for n in ["cron", "fs", "llm_peer", "semtext", "fetch", "mentions", "reactor"] { h.load_pack(n, &std::fs::read_to_string(root.join(format!("membrane/packs/{n}.c1f"))).unwrap()).unwrap(); }
    h.rebuild();
    h
}
/// a reactor at the bottom whose model peer is `staged`, and a thing it may write
fn staged(h: &Host) {
    h.born("Peer:claude", "Peer", props(json!({"staged": true})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "returns": "text"})), "person");
    h.pump();
}
/// the model's answer to a request: the JSON text of a list
fn say(h: &Host, rid: &str, list: J) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!("done")); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!("stop"));
    h.feed_val(&format!("claude::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.feed_val(&format!("claude::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": list.to_string()}))), 1.0);
    h.pump();
}
fn user(h: &Host, rid: &str) -> String { h.get(&format!("membrane::LlmMsg:{rid}:0"), "content").as_str().unwrap_or("").to_string() }

#[test]
fn a_staged_reactor_is_asked_the_stages_in_order_with_no_tools_and_a_schema_and_what_the_earlier_ones_said() {
    let h = host();
    staged(&h);
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-1"));
    let q = "membrane::LlmRequest:Reactor-1-1";
    assert_eq!(h.get(q, "tools"), json!([]), "a staged stage has no tools");
    assert_eq!(h.get(q, "settings")["schema"], json!({"type": "array", "items": {"type": "array", "items": {"type": "string"}, "minItems": 1, "maxItems": 1}}));
    assert!(user(&h, "Reactor-1-1").contains("`examine`"), "the first stage is examine: {}", user(&h, "Reactor-1-1"));
    say(&h, "Reactor-1-1", json!([["Thing:a"]]));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"));
    let t = user(&h, "Reactor-1-2");
    assert!(t.contains("`think`") && t.contains("Thing:a") && t.contains("n = 1"), "think is shown what examine read: {t}");
    say(&h, "Reactor-1-2", json!([["the person wants n to be 5"]]));
    let e = user(&h, "Reactor-1-3");
    assert!(e.contains("`edit`") && e.contains("the person wants n to be 5"), "{e}");
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-3", "settings")["schema"]["items"]["minItems"], json!(3));
    say(&h, "Reactor-1-3", json!([["Thing:a", "n", "5"]]));
    assert_eq!(h.get("Thing:a", "n"), json!("5"), "the edit stage's call is written");
    assert!(user(&h, "Reactor-1-4").contains("`return`"));
    say(&h, "Reactor-1-4", json!([["It is 5 now."]]));
    assert_eq!(h.get("Reactor:1", "report")["text"], json!("It is 5 now."), "the return stage's words are the report");
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "the turn is over and nothing more is asked");
}

#[test]
fn a_stage_that_has_nothing_to_do_answers_an_empty_list_and_the_next_is_asked() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([]));
    say(&h, "Reactor-1-2", json!([]));
    say(&h, "Reactor-1-3", json!([]));
    assert_eq!(h.get("Thing:a", "n"), json!(1));
    say(&h, "Reactor-1-4", json!([["Hello."]]));
    assert_eq!(h.get("Reactor:1", "report")["text"], json!("Hello."));
}

#[test]
fn a_wrong_shape_is_asked_again_with_the_explicit_error_and_the_stage_does_not_move() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!({"reply": ["x"]}));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"));
    let t = user(&h, "Reactor-1-2");
    assert!(t.contains("`examine`") && t.contains("Your last answer failed") && t.contains("list of argument lists"), "{t}");
}

#[test]
fn an_edit_of_a_property_the_entity_does_not_have_is_refused_in_words_and_nothing_is_written() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([]));
    say(&h, "Reactor-1-2", json!([]));
    say(&h, "Reactor-1-3", json!([["Thing:a", "colour", "green"]]));
    assert_eq!(h.get("Thing:a", "colour"), J::Null);
    let t = user(&h, "Reactor-1-4");
    assert!(t.contains("`edit`") && t.contains("Your last answer failed") && t.contains("Thing:a has no property \"colour\""), "{t}");
}

#[test]
fn the_return_stage_must_say_something() {
    let h = host();
    staged(&h);
    for i in 1..=3 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-4", json!([]));
    assert_eq!(h.get("Reactor:1", "report"), J::Null);
    assert!(user(&h, "Reactor-1-5").contains("Your last answer failed"));
}

#[test]
fn an_example_copied_word_for_word_is_not_an_entity_and_is_refused() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([]));
    say(&h, "Reactor-1-2", json!([]));
    say(&h, "Reactor-1-3", json!([["<an entity id>", "<a property of it>", "<the new value>"]]));
    let t = user(&h, "Reactor-1-4");
    assert!(t.contains("`edit`") && t.contains("is not an address"), "{t}");
}

#[test]
fn the_system_text_is_the_general_prompt_so_the_model_knows_where_the_help_is() {
    let h = host();
    staged(&h);
    assert!(h.get("membrane::LlmMsg:Reactor-1-1:s", "content").as_str().unwrap().contains("Help:index"));
}

#[test]
fn a_message_of_the_chat_is_not_written_by_the_edit_stage() {
    let h = host();
    staged(&h);
    h.born("membrane::Chat:main:message:1-1", "ChatMessage", props(json!({"text": "hi", "sent_by": ""})), "person");
    h.pump();
    say(&h, "Reactor-1-1", json!([]));
    say(&h, "Reactor-1-2", json!([]));
    say(&h, "Reactor-1-3", json!([["membrane::Chat:main:message:1-1", "text", "Linux"]]));
    assert_eq!(h.get("membrane::Chat:main:message:1-1", "text"), json!("hi"));
    assert!(user(&h, "Reactor-1-4").contains("write nothing there"));
}

#[test]
fn the_chat_takes_only_a_post_from_the_edit_stage_whatever_way_it_is_written() {
    for (e, p) in [("Chat:main:message:1-1", "text"), ("Chat:main", "waiting"), ("membrane::Chat:main", "report")] {
        let h = host();
        staged(&h);
        say(&h, "Reactor-1-1", json!([]));
        say(&h, "Reactor-1-2", json!([]));
        say(&h, "Reactor-1-3", json!([[e, p, "x"]]));
        assert!(user(&h, "Reactor-1-4").contains("write nothing there"), "{e}.{p}");
    }
}

#[test]
fn the_edit_question_carries_the_staged_help_and_no_other_question_does() {
    let h = host();
    staged(&h);
    h.born("Help:staged", "Help", props(json!({"text": "HOW-TO-ANSWER-STAGES"})), "person");
    h.pump();
    say(&h, "Reactor-1-1", json!([]));
    say(&h, "Reactor-1-2", json!([]));
    assert!(user(&h, "Reactor-1-3").contains("HOW-TO-ANSWER-STAGES"), "the edit question");
    assert!(!user(&h, "Reactor-1-2").contains("HOW-TO-ANSWER-STAGES"), "the think question");
}

#[test]
fn a_value_that_is_a_json_object_or_list_is_written_as_that_and_any_other_value_as_text() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([]));
    say(&h, "Reactor-1-2", json!([]));
    say(&h, "Reactor-1-3", json!([["Thing:a", "n", "{\"id\": \"1\", \"argv\": [\"uname\", \"-a\"]}"]]));
    assert_eq!(h.get("Thing:a", "n"), json!({"id": "1", "argv": ["uname", "-a"]}));
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([]));
    say(&h, "Reactor-1-2", json!([]));
    say(&h, "Reactor-1-3", json!([["Thing:a", "n", "[not json"]]));
    assert_eq!(h.get("Thing:a", "n"), json!("[not json"));
}

fn continuous(h: &Host) {
    h.born("Peer:claude", "Peer", props(json!({"staged": true, "continuous": true})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "returns": "text"})), "person");
    h.pump();
}

#[test]
fn a_continuous_reactor_starts_the_next_turn_at_examine_when_the_last_stage_is_taken_and_return_may_be_empty() {
    let h = host();
    continuous(&h);
    for round in 0..3 {
        let base = round * 4;
        for i in 1..=4 {
            let rid = format!("Reactor-1-{}", base + i);
            assert_eq!(h.get("Reactor:1", "open"), json!(rid.clone()), "round {round} stage {i}");
            assert!(user(&h, &rid).contains(["`examine`", "`think`", "`edit`", "`return`"][i - 1]), "{}", user(&h, &rid));
            say(&h, &rid, json!([]));
        }
    }
    assert_eq!(h.get("Reactor:1", "report"), J::Null, "an empty return says nothing");
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-13"), "and the next turn is already asked");
}

#[test]
fn a_reactor_that_is_not_continuous_waits_for_a_change_after_its_turn() {
    let h = host();
    staged(&h);
    for i in 1..=3 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-4", json!([["Hello."]]));
    assert_eq!(h.get("Reactor:1", "open"), J::Null);
}

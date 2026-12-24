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
fn a_round_asks_recall_examine_think_and_edit_in_order_with_no_tools_a_schema_and_what_the_earlier_ones_said() {
    let h = host();
    staged(&h);
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-1"));
    let q = "membrane::LlmRequest:Reactor-1-1";
    assert_eq!(h.get(q, "tools"), json!([]), "a staged stage has no tools");
    assert_eq!(h.get(q, "settings")["schema"], json!({"type": "array", "items": {"type": "array", "items": {"type": "string"}, "minItems": 1, "maxItems": 1}}));
    assert_eq!(h.get(q, "settings")["reasoning_effort"], json!("none"), "a stage answers at once");
    assert!(user(&h, "Reactor-1-1").contains("`recall`"), "{}", user(&h, "Reactor-1-1"));
    say(&h, "Reactor-1-1", json!([]));
    assert!(user(&h, "Reactor-1-2").contains("`examine`"));
    say(&h, "Reactor-1-2", json!([["Thing:a"]]));
    let t = user(&h, "Reactor-1-3");
    assert!(t.contains("`think`") && t.contains("Thing:a") && t.contains("n = 1"), "think is shown what examine read: {t}");
    say(&h, "Reactor-1-3", json!([["the person wants n to be 5"]]));
    let e = user(&h, "Reactor-1-4");
    assert!(e.contains("`edit`") && e.contains("the person wants n to be 5"), "{e}");
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-4", "settings")["schema"]["items"]["minItems"], json!(3));
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5"]]));
    assert_eq!(h.get("Thing:a", "n"), json!("5"), "the edit stage's call is written");
    let r = user(&h, "Reactor-1-5");
    assert!(r.contains("`advance`") && r.contains("Thing:a: ") && r.contains("n = 5"), "a round that wrote is told what was written and asked to advance: {r}");
    say(&h, "Reactor-1-5", json!([["n is five"]]));
    assert!(user(&h, "Reactor-1-6").contains("`recall`"), "then the next round starts at recall");
    say(&h, "Reactor-1-6", json!([]));
    say(&h, "Reactor-1-7", json!([]));
    say(&h, "Reactor-1-8", json!([]));
    say(&h, "Reactor-1-9", json!([]));
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "a round whose edit is empty ends the turn");
}

#[test]
fn a_recall_query_is_a_note_that_is_retired_when_the_turn_ends() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([["green"]]));
    assert_eq!(h.get("Memory:rq-Reactor-1-1-0", "text"), json!("green"));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"));
    assert!(user(&h, "Reactor-1-2").contains("`examine`"));
    for i in 2..=4 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    assert_eq!(h.get("Reactor:1", "open"), J::Null);
    assert_eq!(h.get("Memory:rq-Reactor-1-1-0", "text"), J::Null, "the note is gone");
}

#[test]
fn a_wrong_shape_is_asked_again_with_the_explicit_error_and_the_stage_does_not_move() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!({"reply": ["x"]}));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"));
    let t = user(&h, "Reactor-1-2");
    assert!(t.contains("`recall`") && t.contains("Your last answer failed") && t.contains("list of argument lists"), "{t}");
}

fn to_edit(h: &Host) { for i in 1..=3 { say(h, &format!("Reactor-1-{i}"), json!([])); } }

#[test]
fn an_edit_of_a_property_the_entity_does_not_have_is_refused_in_words_and_nothing_is_written() {
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Thing:a", "colour", "green"]]));
    assert_eq!(h.get("Thing:a", "colour"), J::Null);
    let t = user(&h, "Reactor-1-5");
    assert!(t.contains("`edit`") && t.contains("Your last answer failed") && t.contains("Thing:a has no property \"colour\""), "{t}");
}

#[test]
fn an_example_copied_word_for_word_is_not_an_entity_and_is_refused() {
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["<an entity id>", "<a property of it>", "<the new value>"]]));
    let t = user(&h, "Reactor-1-5");
    assert!(t.contains("`edit`") && t.contains("is not an address"), "{t}");
}

#[test]
fn the_system_text_is_the_general_prompt_so_the_model_knows_where_the_help_is() {
    let h = host();
    staged(&h);
    assert!(h.get("membrane::LlmMsg:Reactor-1-1:s", "content").as_str().unwrap().contains("Help:index"));
}

#[test]
fn the_edit_question_carries_the_staged_help_and_no_other_question_does() {
    let h = host();
    staged(&h);
    h.born("Help:staged", "Help", props(json!({"text": "HOW-TO-ANSWER-STAGES"})), "person");
    h.pump();
    to_edit(&h);
    assert!(user(&h, "Reactor-1-4").contains("HOW-TO-ANSWER-STAGES"), "the edit question");
    assert!(!user(&h, "Reactor-1-3").contains("HOW-TO-ANSWER-STAGES"), "the think question");
}

#[test]
fn a_value_that_is_a_json_object_or_list_is_written_as_that_and_any_other_value_as_text() {
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "{\"id\": \"1\", \"argv\": [\"uname\", \"-a\"]}"]]));
    assert_eq!(h.get("Thing:a", "n"), json!({"id": "1", "argv": ["uname", "-a"]}));
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "[not json"]]));
    assert_eq!(h.get("Thing:a", "n"), json!("[not json"));
}

#[test]
fn the_chat_takes_only_a_post_from_the_edit_stage_whatever_way_it_is_written() {
    for (e, p) in [("Chat:main:message:1-1", "text"), ("Chat:main", "waiting"), ("membrane::Chat:main", "report"), ("membrane::Chat:main:message:1-1", "text")] {
        let h = host();
        staged(&h);
        to_edit(&h);
        say(&h, "Reactor-1-4", json!([[e, p, "x"]]));
        assert!(user(&h, "Reactor-1-5").contains("write nothing there"), "{e}.{p}");
    }
}

#[test]
fn a_post_is_the_words_of_the_reactor_with_an_id_and_needs_words() {
    let h = host();
    staged(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"post": null})), "person");
    h.pump();
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Chat:main", "post", "hello"]]));
    assert!(user(&h, "Reactor-1-5").contains("{\"text\""), "a post is an object: {}", user(&h, "Reactor-1-5"));
    say(&h, "Reactor-1-5", json!([["Chat:main", "post", "{\"text\": \"Hello there.\"}"]]));
    let post = h.get("membrane::Chat:main", "post");
    assert_eq!(post["text"], json!("Hello there."));
    assert_eq!(post["by"], json!("reactor"));
    assert_eq!(post["via"], json!("reactor"));
    assert!(post["id"].as_str().unwrap().contains("Reactor-1-5"), "{post}");
}

#[test]
fn an_empty_edit_while_a_person_waits_and_nothing_is_pending_is_asked_again_in_words() {
    let h = host();
    h.born("Peer:claude", "Peer", props(json!({"staged": true})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "unanswered": [{"eid": "m1", "text": "hi"}]})), "person");
    h.pump();
    let first = user(&h, "Reactor-1-1");
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([]));
    let t = user(&h, "Reactor-1-5");
    assert!(t.contains("`edit`") && t.contains("waits and nothing you wrote answers it") && t.contains(r#"[["Chat:main", "post", "#), "{t}");
    assert!(!t.contains("perfectly good answer"), "the question must not call an empty list good while it refuses one: {t}");
    assert!(first.contains("perfectly good answer"), "an empty list stays a good answer to the other stages: {first}");
}

#[test]
fn a_reactor_that_is_not_continuous_waits_for_a_change_after_its_turn() {
    let h = host();
    staged(&h);
    for i in 1..=4 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    assert_eq!(h.get("Reactor:1", "open"), J::Null);
}

fn continuous(h: &Host) {
    h.born("Peer:claude", "Peer", props(json!({"staged": true, "continuous": true})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude"})), "person");
    h.pump();
}

#[test]
fn a_post_in_the_answer_that_starts_something_in_a_peer_is_refused_until_its_result_is_seen() {
    let h = host();
    staged(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"post": null})), "person");
    h.born("Vm:os", "Vm", props(json!({"link": "up"})), "person");
    h.pump();
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["os::Process:u1", "spawn", "{\"id\": \"1\", \"argv\": [\"uname\"]}"], ["Chat:main", "post", "{\"text\": \"Darwin\"}"]]));
    assert_eq!(h.get("membrane::Chat:main", "post"), J::Null, "nothing was written");
    assert!(user(&h, "Reactor-1-5").contains("do not know its result yet"), "{}", user(&h, "Reactor-1-5"));
}

#[test]
fn the_log_shows_what_an_edit_wrote_as_the_entity_is_now_and_not_as_it_was_written() {
    let h = host();
    staged(&h);
    to_edit(&h);
    h.write("Thing:a", "n", json!("6"), "person");
    h.pump();
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5"]]));
    let t = user(&h, "Reactor-1-5");
    assert!(t.contains("n = 5") && !t.contains("n = 6"), "the log of the round shows the entity as it is, with what was written: {t}");
}

#[test]
fn an_entity_that_was_shown_there_and_is_gone_no_longer_holds_the_turn_and_a_post_is_taken() {
    let h = host();
    staged(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"post": null})), "person");
    h.pump();
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5"]]));
    for i in 5..=8 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    h.write("Thing:a", "retire", json!(true), "person");
    h.pump();
    say(&h, "Reactor-1-9", json!([["Chat:main", "post", "{\"text\": \"Done.\"}"]]));
    assert_eq!(h.get("membrane::Chat:main", "post")["text"], json!("Done."), "gone is settled, not pending: {}", user(&h, "Reactor-1-10"));
}

#[test]
fn a_staged_turn_that_was_out_when_the_seat_stopped_begins_again_at_recall_after_the_start() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([]));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"));
    cliffvm::host::boot_started(&h, &Map::new(), true);
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-3"), "the lost request is not waited for");
    assert!(user(&h, "Reactor-1-3").contains("`recall`"), "{}", user(&h, "Reactor-1-3"));
}

#[test]
fn a_staged_reactor_whose_peer_the_seat_runs_asks_only_when_that_peer_is_up() {
    let h = host();
    h.born("Peer:claude", "Peer", props(json!({"staged": true, "entry": {"name": "claude", "ns": "claude"}})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "returns": "text"})), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "the peer is not up: nothing is asked");
    h.born("Vm:claude", "Vm", props(json!({"link": "up"})), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-1"), "the peer is up: the turn is asked");
}

#[test]
fn a_question_the_peer_never_took_is_asked_again_after_120_seconds_and_one_it_took_is_waited_for() {
    let h = host();
    staged(&h);
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-1"));
    h.write("Reactor:1", "asked_at", json!(1.0), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "no Reply for it: it was never taken");
    assert!(user(&h, "Reactor-1-2").contains("`recall`"), "the same stage is asked again: [{}]", user(&h, "Reactor-1-2"));
    h.feed_val("claude::Reply:Reactor-1-2", LinkVal::Props(props(json!({"state": "running"}))), 1.0);
    h.write("Reactor:1", "asked_at", json!(1.0), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "the peer took it: it is waited for");
}

#[test]
fn an_answer_for_the_open_request_is_taken_even_when_no_stage_is_set() {
    let h = host();
    staged(&h);
    h.write("Reactor:1", "sti", J::Null, "person");
    h.pump();
    say(&h, "Reactor-1-1", json!([]));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "the answer was taken and the next stage asked");
    assert!(user(&h, "Reactor-1-2").contains("`examine`"), "{}", user(&h, "Reactor-1-2"));
}

#[test]
fn a_post_is_stamped_with_the_time_its_round_began_so_a_later_message_is_not_answered_by_it() {
    let h = host();
    staged(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"post": null})), "person");
    h.pump();
    let began = h.get("Reactor:1", "sturn_at");
    assert!(began.as_f64().is_some(), "the turn has a start: {began}");
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Chat:main", "post", "{\"text\": \"Hi.\"}"]]));
    assert_eq!(h.get("membrane::Chat:main", "post")["at"], began, "the reply is stamped with the start of its round");
    for i in 5..=7 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    assert!(h.get("Reactor:1", "sturn_at").as_f64().unwrap() > began.as_f64().unwrap(), "the next round has a later start: a message that came in between is covered by its post");
}

#[test]
fn an_entity_the_edit_stage_wrote_that_is_already_settled_is_not_held() {
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5"]]));
    assert_eq!(h.get("Reactor:1", "held"), json!([]), "Thing:a is there and settled: nothing to wait on");
}

fn to_edit_c(h: &Host) { for i in 1..=3 { say(h, &format!("Reactor-1-{i}"), json!([])); } }

#[test]
fn a_sleep_as_the_last_call_ends_the_turn_and_the_next_one_waits_for_its_seconds() {
    let h = host();
    continuous(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"post": null})), "person");
    to_edit_c(&h);
    say(&h, "Reactor-1-4", json!([["Chat:main", "sleep", "600"]]));
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "sleeping: no next turn is asked");
    assert_eq!(h.get("Reactor:1", "sleep_for"), json!(600));
    assert!(h.get("membrane::Chat:main", "sleep").is_null(), "nothing is written to the chat");
}

#[test]
fn the_sleep_ends_when_its_seconds_have_passed() {
    let h = host();
    continuous(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"post": null})), "person");
    to_edit_c(&h);
    say(&h, "Reactor-1-4", json!([["Chat:main", "sleep", "600"]]));
    h.write("Reactor:1", "sleep_at", json!(1.0), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-5"), "the next turn starts at recall");
}

#[test]
fn a_sleep_that_is_not_the_last_call_or_not_a_number_is_refused() {
    let h = host();
    continuous(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"post": null})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    to_edit_c(&h);
    say(&h, "Reactor-1-4", json!([["Chat:main", "sleep", "60"], ["Thing:a", "n", "5"]]));
    assert!(h.get("Reactor:1", "serr").as_str().unwrap().contains("last"), "{}", h.get("Reactor:1", "serr"));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-5"), "asked again");
    say(&h, "Reactor-1-5", json!([["Chat:main", "sleep", "soon"]]));
    assert!(h.get("Reactor:1", "serr").as_str().unwrap().contains("number"), "{}", h.get("Reactor:1", "serr"));
}

#[test]
fn a_message_of_the_person_wakes_a_sleeping_reactor() {
    let h = host();
    continuous(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"post": null})), "person");
    to_edit_c(&h);
    say(&h, "Reactor-1-4", json!([["Chat:main", "sleep", "600"]]));
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "asleep");
    h.write("Reactor:1", "unanswered", json!([{"eid": "m1", "text": "hi"}]), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-5"), "a message wakes it: the next turn starts at recall");
}

#[test]
fn an_edit_that_wrote_something_is_followed_by_advance_and_an_empty_one_is_not() {
    let h = host();
    staged(&h);
    for i in 1..=3 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5"]]));
    assert!(user(&h, "Reactor-1-5").contains("`advance`"), "{}", user(&h, "Reactor-1-5"));
    say(&h, "Reactor-1-5", json!([["I wrote n and wait for nothing"]]));
    assert!(user(&h, "Reactor-1-6").contains("`recall`"), "the next round starts at recall: {}", user(&h, "Reactor-1-6"));
    let h2 = host();
    staged(&h2);
    for i in 1..=4 { say(&h2, &format!("Reactor-1-{i}"), json!([])); }
    assert_eq!(h2.get("Reactor:1", "open"), J::Null, "an empty edit ends the turn, with no advance");
}

#[test]
fn the_note_of_advance_is_all_the_next_round_starts_with() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([["one old word"]]));
    say(&h, "Reactor-1-2", json!([]));
    say(&h, "Reactor-1-3", json!([["the old plan"]]));
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5"]]));
    assert!(user(&h, "Reactor-1-5").contains("the old plan"), "inside the round the log is whole");
    say(&h, "Reactor-1-5", json!([["keep: n is five, nothing runs"]]));
    let q = user(&h, "Reactor-1-6");
    assert!(q.contains("keep: n is five, nothing runs"), "{q}");
    assert!(!q.contains("the old plan") && !q.contains("one old word"), "the log of the round is cleared: {q}");
}

#[test]
fn a_reactor_asked_all_the_time_cannot_end_a_turn_with_an_empty_edit_but_can_sleep_or_write() {
    let h = host();
    continuous(&h);
    let first = user(&h, "Reactor-1-1");
    assert!(first.contains("perfectly good answer"), "the other stages keep it: {first}");
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([]));
    let t = user(&h, "Reactor-1-5");
    assert!(t.contains("`edit`") && t.contains("Your last answer failed") && t.contains("asked all the time") && t.contains(r#"[["Chat:main", "sleep", "#), "{t}");
    assert!(!t.contains("perfectly good answer"), "{t}");
    say(&h, "Reactor-1-5", json!([["Chat:main", "sleep", "600"]]));
    assert_eq!(h.get("Reactor:1", "serr"), J::Null, "a sleep is a call and is taken");
}

#[test]
fn a_reactor_that_is_not_asked_all_the_time_still_ends_its_turn_with_an_empty_edit() {
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([]));
    assert_eq!(h.get("Reactor:1", "serr"), J::Null);
}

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
/// the chat pack, for the tests whose answers are messages of the chat
/// a person's message waits in the chat: the chat may answer (docs/reactor.md, "The chat stage")
fn person_waits(h: &Host) {
    h.born("membrane::Chat:main:message:000-w", "Chat", props(json!({"text": "hello?", "at": 0.5, "via": "chat"})), "person");
    h.write("membrane::Chat:main", "last_person", json!("membrane::Chat:main:message:000-w"), "person");
    h.write("membrane::Chat:main", "members", json!(["membrane::Chat:main:message:000-w"]), "person");
    h.pump();
}
fn chat(h: &Host) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for n in ["door", "chat"] { h.load_pack(n, &std::fs::read_to_string(root.join(format!("membrane/packs/{n}.c1f"))).unwrap()).unwrap(); }
    h.rebuild();
    cliffvm::host::boot_started(h, &Map::new(), true);
    h.pump();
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
/// the refusals the reactor keeps (the stage and the words), as one text
fn mist(h: &Host) -> String { h.get("Reactor:1", "smist").as_array().map(|a| a.iter().map(|m| format!("{}: {}", m["s"].as_str().unwrap_or(""), m["x"].as_str().unwrap_or(""))).collect::<Vec<_>>().join(" | ")).unwrap_or_default() }
fn user(h: &Host, rid: &str) -> String { h.get(&format!("membrane::LlmMsg:{rid}:0"), "content").as_str().unwrap_or("").to_string() }

#[test]
fn a_wrong_shape_is_not_asked_again_the_next_question_carries_the_explicit_error() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!({"reply": ["x"]}));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"));
    assert_eq!(h.get("Reactor:1", "sname"), json!("examine"), "the stage moved on");
    let t = mist(&h);
    assert!(t.contains("think: "), "{t}");
}

fn to_edit(h: &Host) { to_edit_from(h, 1); }
/// the first two questions of a round that starts at request `n`
fn to_edit_from(h: &Host, n: usize) { for i in n..n + 3 { say(h, &format!("Reactor-1-{i}"), json!([])); } }

#[test]
fn an_edit_of_a_property_the_entity_does_not_have_is_refused_in_words_and_nothing_is_written() {
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Thing:a", "colour", "green"]]));
    assert_eq!(h.get("Thing:a", "colour"), J::Null);
    let t = mist(&h);
    assert!(t.contains("edit: "), "{t}");
}

#[test]
fn an_example_copied_word_for_word_is_not_an_entity_and_is_refused() {
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["<an entity id>", "<a property of it>", "<the new value>"]]));
    let t = mist(&h);
    assert!(t.contains("edit: "), "{t}");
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
fn the_chat_takes_only_the_text_of_a_new_message_from_the_edit_stage_whatever_way_it_is_written() {
    for (e, p) in [("Chat:main", "waiting"), ("membrane::Chat:main", "report"), ("Chat:main:message:1-1", "at")] {
        let h = host();
        chat(&h);
        staged(&h);
        to_edit(&h);
        say(&h, "Reactor-1-4", json!([[e, p, "x"]]));
        assert!(!mist(&h).is_empty(), "{e}.{p}");
    }
}

#[test]
fn a_message_is_made_by_an_edit_stamped_as_the_reactors_and_joins_the_chat_by_the_members_of_the_chat() {
    let h = host();
    chat(&h);
    staged(&h);
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main"})), "person");
    h.pump();
    person_waits(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Chat:main:message:1-r1", "text", "Hello there."]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("fork"));
    assert_eq!(h.get("membrane::Chat:main", "members"), json!(["membrane::Chat:main:message:000-w"]), "a message that is only made is not delivered");
    let m = "membrane::Chat:main:message:1-r1";
    for i in 5..=6 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-7", json!([["made it", "false"]]));
    for i in 8..=10 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-11", json!([["Chat:main", "members", format!("[\"{m}\"]")]]));
    assert_eq!(h.get("membrane::Chat:main", "members"), json!([m]));
    assert_eq!(h.get(m, "text"), json!("Hello there."));
    assert_eq!(h.get(m, "sent_by"), json!("reactor"));
    assert_eq!(h.get(m, "via"), json!("reactor"));
    assert!(h.get(m, "at").as_f64().is_some(), "the reply is stamped with the start of its round");
}

#[test]
fn the_members_of_the_chat_that_are_not_a_json_list_are_refused_and_the_chat_keeps_its_list() {
    let h = host();
    chat(&h);
    staged(&h);
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main"})), "person");
    h.pump();
    person_waits(&h);
    to_edit(&h);
    let m = "membrane::Chat:main:message:1-r1";
    // the model's answer has a bracket too many: it is not a list, and it must not be stored as a text that every getter of the chat then trips over
    say(&h, "Reactor-1-4", json!([["Chat:main:message:1-r1", "text", "Hello there."], ["Chat:main", "members", format!("[\"{m}\"]]")]]));
    assert!(!h.get("membrane::Chat:main", "members").is_string(), "a text is never stored as the members: {}", h.get("membrane::Chat:main", "members"));
    assert!(mist(&h).contains("not a JSON list"), "the model is told why: {}", mist(&h));
}

#[test]
fn a_message_made_and_put_in_the_chat_in_one_answer_is_delivered_and_stamped_with_the_start_of_its_round() {
    let h = host();
    chat(&h);
    staged(&h);
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main"})), "person");
    h.pump();
    person_waits(&h);
    to_edit(&h);
    let m = "membrane::Chat:main:message:1-r1";
    say(&h, "Reactor-1-4", json!([["Chat:main:message:1-r1", "text", "Hello there."], ["Chat:main", "members", format!("[\"{m}\"]")]]));
    assert_eq!(h.get("membrane::Chat:main", "members"), json!([m]), "{}", mist(&h));
    assert_eq!(h.get(m, "text"), json!("Hello there."));
    assert_eq!(h.get(m, "sent_by"), json!("reactor"));
    assert_eq!(h.get(m, "at"), h.get("Reactor:1", "sturn_at"), "the reply is stamped with the start of its round");
    assert!(h.exists("membrane::Chat:main:time:1-r1:main"), "it has its place in the history");
}

#[test]
fn a_message_the_edit_made_is_there_at_once_so_nothing_is_held_for_it() {
    let h = host();
    chat(&h);
    staged(&h);
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main"})), "person");
    h.pump();
    person_waits(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Chat:main:message:1-r1", "text", "Hello there."]]));
    say(&h, "Reactor-1-5", json!([["Chat:main:message:1-r1", "Chat:main"]]));
    say(&h, "Reactor-1-6", json!([]));
    assert_ne!(h.get("Reactor:1", "sname"), json!("hold"), "a message is not on its way: it is made");
}

#[test]
fn a_message_that_exists_is_not_written_and_a_chat_takes_only_a_new_message_with_its_text() {
    let h = host();
    chat(&h);
    staged(&h);
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main"})), "person");
    h.born("membrane::Chat:main:message:0-p", "Thing", props(json!({"text": "from the person"})), "person");
    h.pump();
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Chat:main:message:0-p", "text", "changed"]]));
    assert_eq!(h.get("membrane::Chat:main:message:0-p", "text"), json!("from the person"), "an existing message is not written");
    assert!(!mist(&h).is_empty(), "the answer is refused");
    say(&h, "Reactor-1-5", json!([]));
    say(&h, "Reactor-1-6", json!([["refused", "false"]]));
    to_edit_from(&h, 7);
    say(&h, "Reactor-1-10", json!([["Chat:main", "name", "x"]]));
    assert_eq!(h.get("membrane::Chat:main", "name"), json!("main"), "the chat itself is not written");
}

#[test]
fn an_empty_edit_while_a_person_waits_and_nothing_is_pending_is_refused_in_words_in_the_next_question() {
    let h = host();
    h.born("Peer:claude", "Peer", props(json!({"staged": true})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "unanswered": [{"eid": "m1", "text": "hi"}]})), "person");
    h.pump();
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([]));
    let t = mist(&h);
    assert!(t.contains("edit: "), "{t}");
}

#[test]
fn a_reactor_that_is_not_continuous_waits_for_a_change_after_its_turn() {
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([]));
    say(&h, "Reactor-1-5", json!([]));
    say(&h, "Reactor-1-6", json!([]));
    say(&h, "Reactor-1-7", json!([["nothing to do", "true"]]));
    assert_eq!(h.get("Reactor:1", "open"), J::Null);
}

fn continuous(h: &Host) {
    h.born("Peer:claude", "Peer", props(json!({"staged": true, "continuous": true})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude"})), "person");
    h.pump();
}

#[test]
fn the_members_of_the_chat_written_in_the_answer_that_starts_something_in_a_peer_are_refused_until_its_result_is_seen() {
    let h = host();
    chat(&h);
    staged(&h);
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main"})), "person");
    h.born("Vm:os", "Vm", props(json!({"link": "up"})), "person");
    h.set_linked("os", true);
    h.feed_val("os::Processes:running", LinkVal::Props(props(json!({"members": []}))), 1.0);
    h.pump();
    to_edit(&h);
    let m = "membrane::Chat:main:message:1-r1";
    say(&h, "Reactor-1-4", json!([["Chat:main:message:1-r1", "text", "Darwin"], ["os::Process:u1", "argv", "[\"uname\"]"], ["Chat:main", "members", format!("[\"{m}\"]")]]));
    assert!(h.get("membrane::Chat:main", "members").as_array().map_or(true, |a| a.is_empty()), "nothing was written");
    assert_eq!(h.get(m, "text"), J::Null, "nothing was written");
    assert!(!mist(&h).is_empty(), "{}", mist(&h));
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
fn an_entity_that_was_shown_there_and_is_gone_no_longer_holds_the_turn_and_a_message_is_taken() {
    let h = host();
    chat(&h);
    staged(&h);
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main"})), "person");
    h.pump();
    person_waits(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5"]]));
    say(&h, "Reactor-1-5", json!([]));
    say(&h, "Reactor-1-6", json!([]));
    say(&h, "Reactor-1-7", json!([["wrote n", "false"]]));
    for i in 8..=10 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    h.write("Thing:a", "retire", json!(true), "person");
    h.pump();
    let m = "membrane::Chat:main:message:1-r1";
    say(&h, "Reactor-1-11", json!([["Chat:main:message:1-r1", "text", "Done."], ["Chat:main", "members", format!("[\"{m}\"]")]]));
    assert_eq!(h.get("membrane::Chat:main", "members"), json!([m]), "gone is settled, not pending: {}", user(&h, "Reactor-1-12"));
}

#[test]
fn a_staged_turn_that_was_out_when_the_seat_stopped_begins_again_at_think_after_the_start() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([]));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"));
    cliffvm::host::boot_started(&h, &Map::new(), true);
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-3"), "the lost request is not waited for");
    assert_eq!(h.get("Reactor:1", "sname"), json!("think"));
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
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "no Reply for it: it was never taken");
    assert_eq!(h.get("Reactor:1", "sname"), json!("think"), "the same stage is asked again");
    h.feed_val("claude::Reply:Reactor-1-2", LinkVal::Props(props(json!({"state": "running"}))), 1.0);
    h.write("Reactor:1", "asked_at", json!(1.0), "person");
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "the peer took it: it is waited for");
}

/// a worker whose model has no peer the seat runs (a `Peer:` made by a write, listed among the models, nothing answers for it): its question will not be taken, so the work ends and its note says which model did not take it; the chat reads the note and tells the person
#[test]
fn a_worker_whose_model_has_no_peer_the_seat_runs_ends_when_its_question_is_not_taken_in_120_seconds() {
    let h = host();
    staged(&h);
    worker(&h);
    assert_eq!(h.get("Reactor:2", "open"), json!("Reactor-2-1"));
    assert_eq!(h.get("ForkReport:w", "text"), J::Null, "the worker is still working");
    h.write("Reactor:2", "asked_at", json!(1.0), "person");
    let note = h.get("ForkReport:w", "text");
    let note = note.as_str().unwrap_or("");
    assert!(note.contains("claude") && note.contains("did not take"), "the note names the model that did not take the question: {note:?}");
    assert_ne!(h.get("Reactor:2", "open"), json!("Reactor-2-2"), "it is not asked again");
}

/// the same worker on a peer the seat runs (an `entry`, up): a question that waits in the peer's queue is asked again as before, and the work goes on
#[test]
fn a_worker_whose_model_peer_the_seat_runs_is_asked_again_when_its_question_is_not_taken_in_120_seconds() {
    let h = host();
    h.born("Peer:claude", "Peer", props(json!({"staged": true, "entry": {"name": "claude", "ns": "claude"}})), "person");
    h.born("Vm:claude", "Vm", props(json!({"link": "up"})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.pump();
    worker(&h);
    assert_eq!(h.get("Reactor:2", "open"), json!("Reactor-2-1"));
    h.write("Reactor:2", "asked_at", json!(1.0), "person");
    assert_eq!(h.get("Reactor:2", "open"), json!("Reactor-2-2"), "asked again");
    assert_eq!(h.get("ForkReport:w", "text"), J::Null, "the work goes on");
}

#[test]
fn an_answer_for_the_open_request_is_taken_even_when_no_stage_is_set() {
    let h = host();
    staged(&h);
    h.write("Reactor:1", "sti", J::Null, "person");
    h.pump();
    say(&h, "Reactor-1-1", json!([]));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "the answer was taken and the next stage asked");
    assert_eq!(h.get("Reactor:1", "sname"), json!("examine"));
}

#[test]
fn a_message_is_stamped_with_the_time_its_round_began_so_a_later_message_is_not_answered_by_it() {
    let h = host();
    chat(&h);
    staged(&h);
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main"})), "person");
    h.pump();
    person_waits(&h);
    let began = h.get("Reactor:1", "sturn_at");
    assert!(began.as_f64().is_some(), "the turn has a start: {began}");
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Chat:main:message:1-r1", "text", "Hi."], ["Chat:main", "members", "[\"membrane::Chat:main:message:1-r1\"]"]]));
    assert_eq!(h.get("membrane::Chat:main:message:1-r1", "at"), began, "the reply is stamped with the start of its round");
    for i in 5..=6 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-7", json!([["said", "false"]]));
    assert!(h.get("Reactor:1", "sturn_at").as_f64().unwrap() > began.as_f64().unwrap(), "the next round has a later start: a message that came in between is covered by its message");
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
    h.born("membrane::Chat:main", "Thing", props(json!({"members": []})), "person");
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
    h.born("membrane::Chat:main", "Thing", props(json!({"members": []})), "person");
    to_edit_c(&h);
    say(&h, "Reactor-1-4", json!([["Chat:main", "sleep", "600"]]));
    h.write("Reactor:1", "sleep_at", json!(1.0), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-5"), "the next turn starts at think");
}

#[test]
fn a_sleep_that_is_not_the_last_call_or_not_a_number_is_refused() {
    let h = host();
    continuous(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"members": []})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    to_edit_c(&h);
    say(&h, "Reactor-1-4", json!([["Chat:main", "sleep", "60"], ["Thing:a", "n", "5"]]));
    assert!(!h.get("Reactor:1", "serr").as_str().unwrap_or("").is_empty(), "the answer is refused");
    assert_eq!(h.get("Reactor:1", "sname"), json!("fork"), "not asked again");
    say(&h, "Reactor-1-5", json!([]));
    say(&h, "Reactor-1-6", json!([]));
    say(&h, "Reactor-1-7", json!([["refused", "false"]]));
    to_edit_from(&h, 8);
    say(&h, "Reactor-1-11", json!([["Chat:main", "sleep", "soon"]]));
    assert!(!h.get("Reactor:1", "serr").as_str().unwrap_or("").is_empty(), "the answer is refused");
}

#[test]
fn a_chat_that_has_answered_is_offered_no_new_message_and_takes_none_until_a_person_or_a_job_asks_for_one() {
    let h = chat_reactor();
    let m = "membrane::Chat:main:message:9-r4";
    let mut all: Vec<String> = vec!["membrane::Chat:main:message:000-w".to_string()];
    all.push(m.to_string());
    chat_to_edit(&h);
    assert!(user(&h, open_of(&h).as_str().unwrap()).contains("To answer the person"), "a person waits: the reply is offered");
    answer(&h, json!([["Chat:main:message:9-r4", "text", "Got it."], ["Chat:main", "members", serde_json::to_string(&all).unwrap()]]));
    // nobody waits now: the round goes on where it was (examine, predict) down to its edit
    for _ in 0..2 { answer(&h, json!([])); }
    assert_eq!(h.get("membrane::Chat:main", "sname"), json!("edit"));
    let open = h.get("membrane::Chat:main", "open").as_str().unwrap().to_string();
    let q = user(&h, &open);
    assert!(!q.contains("To answer the person") && !q.contains("message:<id>") && !q.contains("Suggested: membrane::Chat:main:message:"), "nothing is waiting: no reply is offered: {q}");
    assert!(!q.contains("Chat:main has members"), "the members are not offered either: {q}");
    all.push("membrane::Chat:main:message:10-r5".to_string());
    say(&h, &open, json!([["Chat:main:message:10-r5", "text", "Got it."], ["Chat:main", "members", serde_json::to_string(&all).unwrap()]]));
    assert!(!h.exists("membrane::Chat:main:message:10-r5"), "the second reply is not made");
    let next = format!("{} || {}", user(&h, h.get("membrane::Chat:main", "open").as_str().unwrap()), h.get("membrane::Chat:main", "smist"));
    assert!(next.contains("nobody is waiting"), "the model is told why in the next question: {next}");
}

#[test]
fn a_chat_is_offered_a_new_message_when_what_it_started_has_come_back_though_nobody_waits() {
    let h = chat_reactor();
    h.born("membrane::Chat:main:message:000-w", "Chat", props(json!({"text": "hello?", "at": 0.5, "via": "chat"})), "person");
    h.write("membrane::Chat:main", "last_reply_at", json!(1.0), "person");
    h.write("membrane::Chat:main", "waiting", json!([]), "person");
    h.pump();
    assert!(h.get("membrane::Chat:main", "unanswered").is_null(), "nobody waits");
    assert_eq!(h.get("membrane::Chat:main", "soffer"), json!(false));
    h.born("Thing:job", "Thing", props(json!({"n": 1})), "person");
    h.write("membrane::Chat:main", "held", json!([{"t": "Thing:job", "c": "the job I started"}]), "person");
    h.pump();
    assert_eq!(h.get("membrane::Chat:main", "soffer"), json!(true), "a job the chat started and waits on is a reason to speak when it changes");
}

#[test]
fn every_message_of_the_person_that_has_no_answer_is_unanswered_oldest_first_even_while_the_ask_waits_to_be_retried() {
    let h = chat_reactor();
    for (id, at) in [("001-a", 5.0), ("002-b", 6.0)] {
        h.born(&format!("membrane::Chat:main:message:{id}"), "Chat", props(json!({"text": id, "at": at, "via": "chat"})), "person");
    }
    h.write("membrane::Chat:main", "waiting", json!(["membrane::Chat:main:message:001-a", "membrane::Chat:main:message:002-b"]), "person");
    h.write("membrane::Chat:main", "last_person", json!("membrane::Chat:main:message:002-b"), "person");
    h.pump();
    let ids = |h: &Host| h.get("membrane::Chat:main", "unanswered").as_array().map(|a| a.iter().map(|m| m["text"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>()).unwrap_or_default();
    assert!(ids(&h).contains(&"001-a".to_string()) && ids(&h).contains(&"002-b".to_string()), "both are unanswered: {:?}", ids(&h));
    assert_eq!(ids(&h).iter().position(|t| t == "001-a") < ids(&h).iter().position(|t| t == "002-b"), true, "oldest first");
    h.write("membrane::Chat:main", "retry_at", json!(1.0e18), "person");
    h.pump();
    assert!(ids(&h).len() >= 2, "a retry wait does not turn the list into an error: {}", h.get("membrane::Chat:main", "unanswered"));
}

#[test]
fn the_machinery_getters_of_the_reactor_are_never_listed_to_the_model_as_what_changed() {
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5"]]));
    for rid in ["Reactor-1-1", "Reactor-1-4", "Reactor-1-5"] {
        let q = user(&h, rid);
        for name in ["fail_text", "helping", "retry_wait", "soffer", "sex"] {
            assert!(!q.contains(&format!("Reactor:1.{name}")), "{name} is the reactor's own machinery, not a change in the world: {q}");
        }
    }
}

#[test]
fn a_members_list_with_an_id_that_is_no_message_is_refused_and_says_which() {
    let h = chat_reactor();
    chat_to_edit(&h);
    let made = "membrane::Chat:main:message:1-r1";
    let ghost = "membrane::Chat:main:message:2-ghost";
    answer(&h, json!([["Chat:main:message:1-r1", "text", "Hi."], ["Chat:main", "members", format!("[\"membrane::Chat:main:message:000-w\", \"{made}\", \"{ghost}\"]")]]));
    let members = h.get("membrane::Chat:main", "members").to_string();
    assert!(!members.contains("ghost"), "an id that is no message never joins the chat: {members}");
    let text = format!("{} || {}", user(&h, h.get("membrane::Chat:main", "open").as_str().unwrap_or("")), h.get("membrane::Chat:main", "smist"));
    assert!(text.contains("2-ghost") && text.contains("is no message"), "the model is told which id and why: {text}");
}

fn sname(h: &Host) -> J { h.get("membrane::Chat:main", "sname") }
fn open_of(h: &Host) -> J { h.get("membrane::Chat:main", "open") }
/// answer the open question of the chat with `list`
fn answer(h: &Host, list: J) -> J { let o = open_of(h); say(h, o.as_str().unwrap(), list); o }

fn now() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64() }
/// a person's message arrives in the chat
fn person_writes(h: &Host, id: &str, at: f64) {
    let m = format!("membrane::Chat:main:message:{id}");
    h.born(&m, "Chat", props(json!({"text": id, "at": at, "via": "chat"})), "person");
    h.write("membrane::Chat:main", "waiting", json!([m]), "person");
    h.write("membrane::Chat:main", "last_person", json!(m), "person");
    h.pump();
}
fn reply(h: &Host, id: &str, members: &[&str]) {
    let m = format!("membrane::Chat:main:message:{id}");
    let mut all: Vec<String> = members.iter().map(|x| x.to_string()).collect();
    all.push(m);
    answer(h, json!([[format!("Chat:main:message:{id}"), "text", "Answer."], ["Chat:main", "members", serde_json::to_string(&all).unwrap()]]));
}

#[test]
fn a_message_that_arrives_mid_round_makes_the_chat_stage_the_next_ask_and_the_round_goes_on_after_it() {
    let h = chat_reactor();
    nobody_waits(&h);
    assert_eq!(sname(&h), json!("think"));
    answer(&h, json!([]));
    assert_eq!(sname(&h), json!("examine"));
    // a message arrives while the examine question is out: that call is not cut
    person_writes(&h, "001-a", now() - 1.0);
    assert_eq!(sname(&h), json!("examine"), "the question in flight stays");
    answer(&h, json!([]));
    assert_eq!(sname(&h), json!("edit"), "the next ask is the chat stage, not predict");
    reply(&h, "10-r1", &["membrane::Chat:main:message:001-a"]);
    assert_eq!(sname(&h), json!("predict"), "the round goes on where it was: the stage it would have run");
}

#[test]
fn two_messages_in_a_row_each_make_the_chat_stage_the_next_ask() {
    let h = chat_reactor();
    nobody_waits(&h);
    answer(&h, json!([]));
    person_writes(&h, "001-a", now() - 1.0);
    answer(&h, json!([]));
    assert_eq!(sname(&h), json!("edit"));
    reply(&h, "10-r1", &["membrane::Chat:main:message:001-a"]);
    assert_eq!(sname(&h), json!("predict"));
    person_writes(&h, "002-b", now() - 0.5);
    answer(&h, json!([]));
    assert_eq!(sname(&h), json!("edit"), "the second message is answered at the next stage too");
    reply(&h, "11-r2", &["membrane::Chat:main:message:001-a", "membrane::Chat:main:message:10-r1", "membrane::Chat:main:message:002-b"]);
    assert_eq!(sname(&h), json!("fork"), "predict's successor is the edit stage itself: the reply was made there and the round goes on after it");
}

#[test]
fn a_message_that_waits_when_a_round_is_at_its_first_stage_is_answered_next_and_the_round_goes_on_at_examine() {
    let h = chat_reactor();
    answer(&h, json!([]));
    assert_eq!(sname(&h), json!("edit"), "a person waits: the next ask is the chat stage");
    reply(&h, "10-r1", &["membrane::Chat:main:message:000-w"]);
    assert_eq!(sname(&h), json!("examine"), "then the round goes on where it was");
}

#[test]
fn a_job_the_round_started_does_not_stop_the_chat_stage_and_the_reply_that_says_so_is_taken() {
    let h = chat_reactor();
    h.born("Vm:os", "Vm", props(json!({"link": "up"})), "person");
    h.set_linked("os", true);
    h.feed_val("os::Processes:running", LinkVal::Props(props(json!({"members": []}))), 1.0);
    nobody_waiting_round_to_fork(&h);
    person_writes(&h, "001-a", now() - 1.0);
    answer(&h, json!([]));
    assert_eq!(sname(&h), json!("edit"), "the person is answered at the next stage though a job is out");
    let m = "membrane::Chat:main:message:10-r1";
    answer(&h, json!([["Chat:main:message:10-r1", "text", "Started it, I will tell you what comes of it."], ["Chat:main", "members", format!("[\"membrane::Chat:main:message:001-a\", \"{m}\"]")]]));
    assert_eq!(h.get(m, "text"), json!("Started it, I will tell you what comes of it."), "the reply is not refused: the job is only started, not pending in a way that hides its result");
}

fn nobody_waiting_round_to_fork(h: &Host) {
    nobody_waits(h);
    for _ in 0..3 { answer(h, json!([])); }
    assert_eq!(sname(h), json!("edit"));
    answer(h, json!([["os::Process:u1", "argv", "[\"uname\"]"]]));
    assert_eq!(sname(h), json!("fork"), "the job is started");
}

#[test]
fn a_worker_never_jumps_to_the_chat_stage() {
    let h = host();
    chat(&h);
    staged(&h);
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main"})), "person");
    h.pump();
    person_waits(&h);
    h.born("Reactor:w", "Reactor", props(json!({"server": "claude", "returns": "text", "report_to": "ForkReport:w", "stack": [{"t": "Thing:a", "c": "", "x": "", "u": "", "k": "fork"}]})), "person");
    h.pump();
    let o = h.get("Reactor:w", "open");
    assert_eq!(h.get("Reactor:w", "sname"), json!("think"));
    say(&h, o.as_str().unwrap(), json!([]));
    assert_eq!(h.get("Reactor:w", "sname"), json!("examine"), "a worker has no person: its round is the usual one");
}

#[test]
fn a_round_with_nobody_waiting_is_unchanged() {
    let h = chat_reactor();
    nobody_waits(&h);
    let mut seen = vec![];
    for _ in 0..12 { if open_of(&h).is_null() { break; } seen.push(sname(&h).as_str().unwrap().to_string()); let n = seen.len(); answer(&h, if seen[n - 1] == "advance" { json!([["done", "true"]]) } else { json!([]) }); }
    assert_eq!(seen[..4], ["think", "examine", "predict", "edit"], "the stages in order: {seen:?}");
    assert!(seen.contains(&"learn".to_string()) && seen.contains(&"advance".to_string()), "the round runs to the advance: {seen:?}");
}

#[test]
fn a_staged_turn_clears_the_flaw_the_frames_mode_left_on_the_reactor() {
    let h = chat_reactor();
    h.write("membrane::Chat:main", "flaw", json!("ERROR: your step already has results and no notes"), "person");
    h.write("membrane::Chat:main", "sti", json!(null), "person");
    h.write("membrane::Chat:main", "open", json!(null), "person");
    h.pump();
    h.write("membrane::Chat:main", "last_reply_at", json!(1.0e12), "person");
    h.write("membrane::Chat:main", "sleep_at", json!(null), "person");
    h.pump();
    h.write("membrane::Chat:main", "sleep_at", json!(1.0), "person");
    h.pump();
    for _ in 0..3 { if open_of(&h).is_null() { break; } answer(&h, json!([])); }
    assert!(h.get("membrane::Chat:main", "flaw").is_null(), "a flaw of the frames mode is not the staged chat's: {}", h.get("membrane::Chat:main", "flaw"));
}

#[test]
fn a_message_of_the_person_wakes_a_sleeping_reactor() {
    let h = host();
    continuous(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"members": []})), "person");
    to_edit_c(&h);
    say(&h, "Reactor-1-4", json!([["Chat:main", "sleep", "600"]]));
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "asleep");
    h.write("Reactor:1", "unanswered", json!([{"eid": "m1", "text": "hi"}]), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-5"), "a message wakes it: the next turn starts at think");
}

#[test]
fn an_empty_edit_of_a_reactor_asked_all_the_time_is_taken() {
    let h = host();
    continuous(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([]));
    assert_eq!(mist(&h), "", "nothing is refused");
    assert_eq!(h.get("Reactor:1", "sname"), json!("fork"), "the round goes on");
}

#[test]
fn a_turn_that_wrote_nothing_rests_until_what_the_reactor_is_shown_changes() {
    let h = host();
    continuous(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"members": []})), "person");
    to_edit_c(&h);
    for i in 4..=6 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-7", json!([["nothing to do", "true"]]));
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "the turn wrote nothing: no next turn is asked");
    assert_eq!(h.get("Reactor:1", "sleep_for"), J::Null, "the rest has no seconds of its own");
    h.write("Reactor:1", "unanswered", json!([{"eid": "m1", "text": "hi"}]), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-8"), "a message of the person asks it again at think");
}

#[test]
fn a_turn_that_wrote_something_starts_the_next_at_once() {
    let h = host();
    continuous(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"members": []})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    to_edit_c(&h);
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5"]]));
    for i in 5..=6 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-7", json!([["wrote n", "true"]]));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-8"), "it did something: the next turn starts at think");
}

#[test]
fn an_empty_edit_is_still_refused_while_a_message_of_the_person_waits() {
    let h = host();
    continuous(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"members": []})), "person");
    h.write("Reactor:1", "unanswered", json!([{"eid": "m1", "text": "hi"}]), "person");
    h.pump();
    to_edit_c(&h);
    say(&h, "Reactor-1-4", json!([]));
    assert!(mist(&h).contains("edit: "), "{}", mist(&h));
}


/// the chat as the reactor at the bottom: its model peer is staged and a person's message waits
fn chat_reactor() -> Host {
    let h = host();
    chat(&h);
    h.born("Peer:claude", "Peer", props(json!({"staged": true})), "person");
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main", "server": "claude", "continuous": true, "parents": ["cls:error", "cls:Chat", "cls:reactor"]})), "person");
    h.pump();
    person_waits(&h);
    h
}
const CHAT: &str = "membrane--Chat-main";
fn chat_to_edit(h: &Host) { for _ in 0..4 { if h.get("membrane::Chat:main", "sname") == json!("edit") { break; } answer(h, json!([])); } }
fn nobody_waits(h: &Host) {
    h.write("membrane::Chat:main", "last_reply_at", json!(5.0), "person");
    h.write("membrane::Chat:main", "waiting", json!([]), "person");
    h.pump();
}
fn chat_mist(h: &Host) -> usize { h.get("membrane::Chat:main", "smist").as_array().map_or(0, |a| a.len()) }

#[test]
fn a_chat_reactor_is_offered_the_id_of_a_new_message_first_and_no_row_of_the_chat_but_the_chat() {
    let h = chat_reactor();
    chat_to_edit(&h);
    assert_eq!(h.get("membrane::Chat:main", "sname"), json!("edit"));
    let sug = h.get("membrane::Chat:main", "ssug");
    let ids: Vec<String> = sug[0].as_str().unwrap().split(", ").map(|s| s.to_string()).collect();
    assert!(ids[0].starts_with("membrane::Chat:main:message:"), "the new message comes first: {ids:?}");
    for e in &ids[1..] { assert!(!e.replace("membrane::", "").starts_with("Chat:") || e.replace("membrane::", "") == "Chat:main", "a row of the chat that no write takes is offered: {e}"); }
    let props = sug[1].as_str().unwrap();
    assert!(props.contains("members") && props.contains("sleep"), "the chat is offered with what is written there: {props}");
    assert!(!props.contains("boots") && !props.contains("last_person"), "what no write takes is not offered: {props}");
    assert!(props.contains("text"), "the new message is offered with its text: {props}");
}

#[test]
fn every_value_a_chat_reactors_edit_offers_is_taken_by_the_seat() {
    for (e, p, v) in [("MSG", "text", "hello"), ("membrane::Chat:main", "members", "[]"), ("Chat:main", "sleep", "60")] {
        let h = chat_reactor();
        chat_to_edit(&h);
        let sug = h.get("membrane::Chat:main", "ssug");
        let ids = sug[0].as_str().unwrap().to_string();
        let e = if e == "MSG" { ids.split(", ").next().unwrap().to_string() } else { e.to_string() };
        assert!(ids.split(", ").any(|x| x.replace("membrane::", "") == e.replace("membrane::", "")), "{e} is offered: {ids}");
        answer(&h, json!([[e, p, v]]));
        assert_eq!(chat_mist(&h), 0, "{e}.{p} is offered and was refused: {}", h.get("membrane::Chat:main", "smist"));
    }
}

#[test]
fn a_fork_is_offered_only_entities_that_have_no_fork() {
    let h = host();
    staged(&h);
    h.born("Peer:local", "Peer", props(json!({"staged": true})), "person");
    h.pump();
    for i in 1..=3 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5"]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("fork"));
    assert!(h.get("Reactor:1", "ssug")[2].as_str().unwrap().contains("Thing:a"), "an entity with no fork is offered");
    say(&h, "Reactor-1-5", json!([["watch it", "local", "Thing:a"]]));
    let mut asked_fork_again = false;
    for i in 6..40 {
        let answer = match h.get("Reactor:1", "sname").as_str().unwrap_or("") { "edit" => json!([["Thing:a", "n", "6"]]), "advance" => json!([["a note", "false"]]), _ => json!([]) };
        if i > 6 && h.get("Reactor:1", "sname") == json!("fork") { asked_fork_again = true; break; }
        say(&h, &format!("Reactor-1-{i}"), answer);
    }
    assert!(asked_fork_again, "the round came to fork again");
    assert!(!h.get("Reactor:1", "ssug")[2].as_str().unwrap().split(", ").any(|x| x == "Thing:a"), "an entity that has a fork is not offered again: {}", h.get("Reactor:1", "ssug"));
}

#[test]
fn a_waiting_message_is_stated_once_as_who_said_what_without_its_record_or_its_recall() {
    let h = host();
    h.born("Peer:claude", "Peer", props(json!({"staged": true})), "person");
    let m = json!({"eid": "membrane::Chat:main:message:1-p", "text": "what is two plus two?", "sent_by": "person", "at": 1.0, "recalled": "REMINDS OF (best first): \"a long old line\""});
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "returns": "text", "unanswered": [m.clone()], "waiting_now": [m.clone()], "newest_unanswered": m.clone(), "delivered": ["a", "b"], "members": ["a", "b"], "last_person": "b"})), "person");
    h.pump();
    let q = user(&h, "Reactor-1-1");
    assert_eq!(q.matches("what is two plus two?").count(), 1, "the message is in the question once: {q}");
    assert!(q.contains("person: what is two plus two?"), "who said what: {q}");
    assert!(!q.contains("REMINDS OF") && !q.contains("recalled") && !q.contains("\"eid\""), "its record and its recall do not ride in the question: {q}");
}

#[test]
fn a_value_that_several_properties_hold_is_listed_once_by_the_first_that_holds_it() {
    let h = host();
    h.born("Peer:claude", "Peer", props(json!({"staged": true})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "returns": "text", "delivered": ["a", "b"], "members": ["a", "b"], "last_person": "b", "boots": 3})), "person");
    h.pump();
    let q = user(&h, "Reactor-1-1");
    let lines: Vec<&str> = q.lines().filter(|l| l.starts_with("Reactor:1.") && l.contains(" -> ")).collect();
    assert_eq!(lines.iter().filter(|l| l.contains("[\"a\",\"b\"]")).count(), 1, "the same list is one line: {lines:?}");
    assert!(!lines.iter().any(|l| l.starts_with("Reactor:1.last_person")), "a member of a listed list is not listed again: {lines:?}");
    assert!(lines.iter().any(|l| l.starts_with("Reactor:1.boots")), "a value no other line holds stays: {lines:?}");
}

#[test]
fn the_worked_reply_the_edit_question_shows_is_an_answer_the_seat_takes_and_delivers() {
    let h = host();
    chat(&h);
    staged(&h);
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main"})), "person");
    h.pump();
    person_waits(&h);
    to_edit(&h);
    let ex = h.get("Reactor:1", "stages")[3][3].as_str().unwrap().replace("<id>", "1-r1");
    let calls: J = serde_json::from_str(&format!("[{ex}]")).expect("the example is a list of calls");
    say(&h, "Reactor-1-4", calls);
    let m = "membrane::Chat:main:message:1-r1";
    assert_eq!(mist(&h), "", "the example the question shows is taken");
    assert_eq!(h.get("membrane::Chat:main", "members"), json!([m]), "the example writes the message and joins it to the chat");
    assert!(!h.get(m, "text").as_str().unwrap_or("").is_empty());
}

#[test]
fn an_empty_list_is_taken_by_the_optional_functions() {
    let h = host();
    staged(&h);
    for (i, want) in [(1, "examine"), (2, "predict"), (3, "edit"), (4, "fork"), (5, "learn")] {
        say(&h, &format!("Reactor-1-{i}"), json!([]));
        assert_eq!(h.get("Reactor:1", "sname"), json!(want), "after {i}: {}", mist(&h));
        assert_eq!(mist(&h), "");
    }
}

// ---- the chat stage (docs/reactor.md, "The chat stage"): the one reactor that talks to the person ----

#[test]
fn a_prediction_whose_condition_cannot_be_evaluated_is_late_when_its_time_is_up_and_runs_its_late_branch() {
    let h = host();
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Prediction:p1", "Prediction", props(json!({"owner": "Reactor:1", "when": "Examine the current state of the system", "by": 1.0, "if_true": "", "if_late": "Thing:a.n = 7"})), "person");
    h.pump();
    assert_eq!(h.get("Prediction:p1", "state"), json!("miss"), "a condition that raises an error is never true: the prediction ends as a miss");
    assert_eq!(h.get("Thing:a", "n"), json!(7), "its late branch ran once");
}

#[test]
fn a_prediction_that_is_not_late_and_whose_condition_cannot_be_evaluated_stays_open() {
    let h = host();
    h.born("Prediction:p1", "Prediction", props(json!({"owner": "Reactor:1", "when": "Examine the current state of the system", "by": 4102444800.0, "if_true": "", "if_late": ""})), "person");
    h.pump();
    assert_eq!(h.get("Prediction:p1", "state"), json!("open"));
}

/// a worker of the chat: a reactor that reports to its caller, as a fork and a think child do
fn worker(h: &Host) {
    h.born("Reactor:2", "Reactor", props(json!({"server": "claude", "returns": "text", "report_to": "ForkReport:w", "stack": [{"t": "Thing:a", "c": "do it", "x": "", "u": "", "k": "fork"}]})), "person");
    h.pump();
}

#[test]
fn a_worker_never_writes_to_the_chat_its_note_is_what_it_has_to_say() {
    for (e, p, v) in [("Chat:main", "members", "[]"), ("Chat:main:message:1-w1", "text", "Hello person."), ("Chat:main", "sleep", "60")] {
        let h = host();
        chat(&h);
        staged(&h);
        h.born("membrane::Chat:main", "Chat", props(json!({"name": "main"})), "person");
        worker(&h);
        for i in 1..=3 { say(&h, &format!("Reactor-2-{i}"), json!([])); }
        assert_eq!(h.get("Reactor:2", "sname"), json!("edit"));
        say(&h, "Reactor-2-4", json!([[e, p, v]]));
        let m = h.get("Reactor:2", "smist").to_string();
        assert!(m.contains("only the chat"), "{e}.{p} by a worker is refused in words: {m}");
        assert!(h.get("membrane::Chat:main", "members").as_array().map_or(true, |a| a.is_empty()), "nothing reached the chat");
    }
}

#[test]
fn a_worker_is_not_offered_the_chat_to_write_and_a_chat_reactor_still_is() {
    let h = host();
    chat(&h);
    staged(&h);
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main"})), "person");
    worker(&h);
    for i in 1..=3 { say(&h, &format!("Reactor-2-{i}"), json!([])); }
    let sug = h.get("Reactor:2", "ssug");
    assert!(!sug[0].as_str().unwrap().contains("Chat:"), "the worker is offered no chat entity: {sug}");
    let c = chat_reactor();
    chat_to_edit(&c);
    assert!(c.get("membrane::Chat:main", "ssug")[0].as_str().unwrap().contains("membrane::Chat:main:message:"), "the chat reactor is offered its new message");
}

/// the messages of a chat as the chat holds them: oldest first, a person's and the reactor's
fn talk(h: &Host, n: usize) -> Vec<String> {
    let ids: Vec<String> = (1..=n).map(|i| format!("membrane::Chat:main:message:{:03}", i)).collect();
    for (i, id) in ids.iter().enumerate() {
        let mine = i % 2 == 1;
        let mut p = json!({"text": format!("turn {}", i + 1), "at": (i + 1) as f64, "refused": "loop: a long old refusal that must not ride in the question"});
        if mine { p["sent_by"] = json!("reactor"); }
        h.born(id, "Chat", props(p), "person");
    }
    h.write("membrane::Chat:main", "members", json!(ids.clone()), "person");
    h.pump();
    ids
}

#[test]
fn the_chat_is_shown_its_last_turns_as_who_said_what_so_it_need_not_read_the_message_entities() {
    let h = chat_reactor();
    talk(&h, 9);
    chat_to_edit(&h);
    let q = user(&h, open_of(&h).as_str().unwrap());
    assert!(q.contains("Last turns: "), "{q}");
    assert!(q.contains("person: turn 9"), "the newest turn is there: {q}");
    assert!(q.contains("reactor: turn 8"), "who said it: {q}");
    assert!(q.contains("turn 4"), "six turns: {q}");
    assert!(!q.contains("turn 3 ") && !q.contains("turn 3|") && !q.contains("person: turn 1 "), "older turns are not: {q}");
    assert!(!q.contains("a long old refusal"), "only the text of a turn rides in the question, not its record: {q}");
}

#[test]
fn a_worker_started_with_no_model_takes_the_work_model_of_the_chat_and_else_the_model_of_its_caller() {
    for (work, want) in [(Some("local"), "local"), (None, "claude")] {
        let h = chat_reactor();
        h.born("Peer:local", "Peer", props(json!({"staged": true})), "person");
        if let Some(w) = work { h.write("membrane::Chat:main", "work_server", json!(w), "person"); }
        h.pump();
        nobody_waits(&h);
        for i in 1..=4 { say(&h, &format!("{CHAT}-{i}"), json!([])); }
        assert_eq!(h.get("membrane::Chat:main", "sname"), json!("fork"));
        say(&h, &format!("{CHAT}-5"), json!([["look into it", "", ""]]));
        assert_eq!(h.get(&format!("Reactor:fork-{CHAT}-5-0"), "server"), json!(want), "{}", h.get("membrane::Chat:main", "smist"));
    }
}

/// a worker whose write to a peer is refused, and writes it again, and is refused with the same words: nothing changed between the two, so the work is over and its note is the refusal
#[test]
fn a_write_to_a_peer_refused_twice_with_the_same_words_ends_the_work_with_those_words() {
    let h = host();
    staged(&h);
    h.born("Vm:os", "Vm", props(json!({"link": "up"})), "person");
    h.set_linked("os", true);
    h.feed_val("os::Processes:running", LinkVal::Props(props(json!({"members": []}))), 1.0);
    h.pump();
    worker(&h);
    for i in 1..=3 { say(&h, &format!("Reactor-2-{i}"), json!([])); }
    let why = "refused: no Process u1: members are the keys";
    let mut rid = 4;
    for _ in 0..2 {
        say(&h, &format!("Reactor-2-{rid}"), json!([["os::Processes:running", "members", "[\"os::Process:u1\"]"]]));
        h.refuse("Reactor:2", why.to_string());
        h.pump();
        rid += 1;
        // the next questions of the round (fork, learn, advance, ...) are answered with nothing
        while h.get("Reactor:2", "sname") != json!("edit") && h.get("ForkReport:w", "text") == J::Null && rid < 40 { say(&h, &format!("Reactor-2-{rid}"), json!([])); rid += 1; }
        if h.get("ForkReport:w", "text") != J::Null { break; }
        while h.get("Reactor:2", "sname") != json!("edit") && rid < 80 { say(&h, &format!("Reactor-2-{rid}"), json!([])); rid += 1; }
    }
    let note = h.get("ForkReport:w", "text");
    assert!(note.as_str().unwrap_or("").contains(why), "the work ended with the refusal as its note: {note} ({})", rid);
}

/// the chat has no caller to report to: the same writes refused with the same words are a refused answer, whose words the next question tells it (so it can tell the person), and nothing is written again
#[test]
fn the_chat_that_writes_the_same_refused_edit_again_is_told_so_and_not_asked_to_loop() {
    let h = host();
    staged(&h);
    h.born("Vm:os", "Vm", props(json!({"link": "up"})), "person");
    h.set_linked("os", true);
    h.feed_val("os::Processes:running", LinkVal::Props(props(json!({"members": []}))), 1.0);
    h.pump();
    to_edit(&h);
    let why = "refused: no Process u1: members are the keys";
    say(&h, "Reactor-1-4", json!([["os::Processes:running", "members", "[\"os::Process:u1\"]"]]));
    h.refuse("Reactor:1", why.to_string());
    h.pump();
    let mut rid = 5;
    while h.get("Reactor:1", "sname") != json!("edit") && rid < 40 { say(&h, &format!("Reactor-1-{rid}"), json!([])); rid += 1; }
    say(&h, &format!("Reactor-1-{rid}"), json!([["os::Processes:running", "members", "[\"os::Process:u1\"]"]]));
    let m = mist(&h);
    assert!(m.contains("the same again") && m.contains(why), "the repeat is a refused answer that says so: {m}");
}

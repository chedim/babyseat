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
    for n in ["cron", "fs", "peer", "llm_peer", "semtext", "fetch", "mentions", "link", "reactor"] { h.load_pack(n, &std::fs::read_to_string(root.join(format!("membrane/packs/{n}.c1f"))).unwrap()).unwrap(); }
    h.rebuild();
    cliffvm::host::boot_started(&h, &Map::new(), true);
    h.pump();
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
fn say(h: &Host, rid: &str, list: J) { say_ns(h, "claude", rid, list) }
fn say_ns(h: &Host, ns: &str, rid: &str, list: J) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!("done")); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!("stop"));
    h.feed_val(&format!("{ns}::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.feed_val(&format!("{ns}::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": list.as_str().map(|t| t.to_string()).unwrap_or_else(|| list.to_string())}))), 1.0);
    h.pump();
}
/// the refusals the reactor keeps (the stage and the words), as one text
fn mist(h: &Host) -> String { [h.get("Reactor:1", "smist"), h.get("Reactor:1", "slearnbad")].iter().filter_map(|v| v.as_array()).map(|a| a.iter().map(|m| format!("{}: {}", m["s"].as_str().unwrap_or(""), m["x"].as_str().unwrap_or(""))).collect::<Vec<_>>().join(" | ")).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" | ") }
fn user(h: &Host, rid: &str) -> String { h.get(&format!("membrane::LlmMsg:{rid}:0"), "content").as_str().unwrap_or("").to_string() }

#[test]
fn a_wrong_shape_is_not_asked_again_the_next_question_carries_the_explicit_error() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!({"reply": ["x"]}));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"));
    assert_eq!(h.get("Reactor:1", "sname"), json!("think"), "the stage moved on");
    let t = mist(&h);
    assert!(t.contains("examine: "), "{t}");
}

fn to_edit(h: &Host) { to_edit_from(h, 1); }
/// an answer that sends on to the next stage, to reach `edit` (think to examine, examine to predict, predict to edit); the others take nothing
fn route(stage: &str) -> J {
    match stage {
        "think" => json!([["look", "", ""]]),
        "examine" => json!([["Peer:claude", "", ""]]),
        "predict" => json!([["${'Peer:claude'}['staged'] == 'never'", "600", "", ""]]),
        _ => json!([]),
    }
}
/// the stage of reactor `r` asked now
fn stage_of(h: &Host, r: &str) -> String { h.get(r, "sname").as_str().unwrap_or("").to_string() }
/// the first two questions of a round that starts at request `n`
/// (no stage is forced: examine sends to think, think to predict, predict to edit, and each is asked only then)
fn to_edit_from(h: &Host, n: usize) {
    say(h, &format!("Reactor-1-{n}"), json!([["Thing:a", "", ""]]));
    say(h, &format!("Reactor-1-{}", n + 1), json!([["look", "", ""]]));
    say(h, &format!("Reactor-1-{}", n + 2), json!([["${'Thing:a'}['n'] == '99'", "600", "", ""]]));
}

#[test]
fn an_edit_of_a_property_the_entity_does_not_have_is_refused_in_words_and_nothing_is_written() {
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Thing:a", "colour", "green", ""]]));
    assert_eq!(h.get("Thing:a", "colour"), J::Null);
    let t = mist(&h);
    assert!(t.contains("edit: "), "{t}");
}

#[test]
fn an_example_copied_word_for_word_is_not_an_entity_and_is_refused() {
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["<an entity id>", "<a property of it>", "<the new value>", ""]]));
    let t = mist(&h);
    assert!(t.contains("edit: "), "{t}");
}

#[test]
fn a_value_that_is_a_json_object_or_list_is_written_as_that_and_any_other_value_as_text() {
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "{\"id\": \"1\", \"argv\": [\"uname\", \"-a\"]}", ""]]));
    assert_eq!(h.get("Thing:a", "n"), json!({"id": "1", "argv": ["uname", "-a"]}));
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "[not json", ""]]));
    assert_eq!(h.get("Thing:a", "n"), json!("[not json"));
}

#[test]
fn a_reactor_that_is_not_continuous_waits_for_a_change_after_its_turn() {
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([]));
    say(&h, "Reactor-1-5", json!([]));
    say(&h, "Reactor-1-6", json!([["nothing to do", "true"]]));
    assert_eq!(h.get("Reactor:1", "open"), J::Null);
}

fn continuous(h: &Host) {
    h.born("Peer:claude", "Peer", props(json!({"staged": true, "continuous": true})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude"})), "person");
    h.pump();
}

#[test]
fn the_log_shows_what_an_edit_wrote_as_the_entity_is_now_and_not_as_it_was_written() {
    let h = host();
    staged(&h);
    to_edit(&h);
    h.write("Thing:a", "n", json!("6"), "person");
    h.pump();
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5", ""]]));
    let t = user(&h, "Reactor-1-5");
    assert!(t.contains("n = 5") && !t.contains("n = 6"), "the log of the round shows the entity as it is, with what was written: {t}");
}

#[test]
fn a_staged_turn_that_was_out_when_the_seat_stopped_begins_again_at_examine_after_the_start() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([]));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"));
    cliffvm::host::boot_started(&h, &Map::new(), true);
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-3"), "the lost request is not waited for");
    assert_eq!(h.get("Reactor:1", "sname"), json!("examine"));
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
fn a_question_out_for_120_seconds_is_asked_again_whether_or_not_the_peer_took_it() {
    let h = host();
    staged(&h);
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-1"));
    h.write("Reactor:1", "asked_at", json!(1.0), "person");
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "no Reply for it: it was never taken");
    assert_eq!(h.get("Reactor:1", "sname"), json!("examine"), "the same stage is asked again");
    // the peer took it (its model process may have died: the bridge stays up and the Reply stays `running`)
    h.feed_val("claude::Reply:Reactor-1-2", LinkVal::Props(props(json!({"state": "running"}))), 1.0);
    h.write("Reactor:1", "asked_at", json!(now() - 5.0), "person");
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "out for less than 120 s: waited for");
    h.write("Reactor:1", "asked_at", json!(1.0), "person");
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-3"), "out for more than 120 s, taken or not: asked again");
}

#[test]
fn a_changed_server_asks_an_open_request_again_at_once_of_the_new_server_even_when_the_old_peer_took_it() {
    let h = host();
    staged(&h);
    h.born("Peer:other", "Peer", props(json!({"staged": true})), "person");
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-1"));
    h.feed_val("claude::Reply:Reactor-1-1", LinkVal::Props(props(json!({"state": "running"}))), 1.0);
    h.write("Reactor:1", "server", json!("other"), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "asked again at once");
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-2", "server"), json!("other"), "of the current server");
}

#[test]
fn a_changed_server_is_not_made_to_wait_out_the_pause_of_the_failures_of_the_old_one() {
    let h = host();
    staged(&h);
    h.born("Peer:other", "Peer", props(json!({"staged": true})), "person");
    fail_ns(&h, "claude", "Reactor-1-1", "the model process died");
    assert!(h.get("Reactor:1", "open").is_null() || h.get("Reactor:1", "open") == json!("Reactor-1-1"), "the failed answer waits for its pause");
    for _ in 0..3 { h.pump(); }
    h.write("Reactor:1", "server", json!("other"), "person");
    h.pump();
    let o = h.get("Reactor:1", "open");
    assert!(!o.is_null() && h.get(&format!("membrane::LlmRequest:{}", o.as_str().unwrap()), "server") == json!("other"), "asked of the new server at once: {o}");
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
    assert!(note.contains("claude") && note.contains("did not take") && note.starts_with("no answer"), "the note names the model that did not take the question: {note:?}");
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
    say(&h, "Reactor-1-1", route("examine"));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "the answer was taken and the next stage asked");
    assert_eq!(h.get("Reactor:1", "sname"), json!("think"));
}

#[test]
fn an_entity_the_edit_stage_wrote_that_is_already_settled_is_not_held() {
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5", ""]]));
    assert_eq!(h.get("Reactor:1", "held"), json!([]), "Thing:a is there and settled: nothing to wait on");
}

fn to_edit_c(h: &Host) { to_edit_from(h, 1); }

#[test]
fn a_sleep_as_the_last_call_ends_the_turn_and_the_next_one_waits_for_its_seconds() {
    let h = host();
    continuous(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"members": []})), "person");
    to_edit_c(&h);
    say(&h, "Reactor-1-4", json!([["Chat:main", "sleep", "600", ""]]));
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
    say(&h, "Reactor-1-4", json!([["Chat:main", "sleep", "600", ""]]));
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
    say(&h, "Reactor-1-4", json!([["Chat:main", "sleep", "60", ""], ["Thing:a", "n", "5", ""]]));
    assert!(!h.get("Reactor:1", "serr").as_str().unwrap_or("").is_empty(), "the answer is refused");
    assert_eq!(h.get("Reactor:1", "sname"), json!("fork"), "not asked again");
    say(&h, "Reactor-1-5", json!([]));
    say(&h, "Reactor-1-6", json!([]));
    say(&h, "Reactor-1-7", json!([["refused", "false"]]));
    h.write("Reactor:1", "unanswered", json!([{"eid": "m1", "text": "hi"}]), "person");
    h.pump();
    to_edit_from(&h, 8);
    say(&h, "Reactor-1-11", json!([["Chat:main", "sleep", "soon", ""]]));
    assert!(!h.get("Reactor:1", "serr").as_str().unwrap_or("").is_empty(), "the answer is refused");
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
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5", ""]]));
    for rid in ["Reactor-1-1", "Reactor-1-4", "Reactor-1-5", ""] {
        let q = user(&h, rid);
        for name in ["fail_text", "helping", "retry_wait", "soffer", "sex"] {
            assert!(!q.contains(&format!("Reactor:1.{name}")), "{name} is the reactor's own machinery, not a change in the world: {q}");
        }
    }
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
    assert_eq!(h.get("Reactor:w", "sname"), json!("examine"));
    say(&h, o.as_str().unwrap(), route("examine"));
    assert_eq!(h.get("Reactor:w", "sname"), json!("think"), "a worker has no person: its round is the usual one");
}

#[test]
fn a_round_with_nobody_waiting_is_unchanged() {
    let h = chat_reactor();
    nobody_waits(&h);
    let mut seen = vec![];
    for _ in 0..12 { if open_of(&h).is_null() { break; } seen.push(sname(&h).as_str().unwrap().to_string()); let n = seen.len(); answer(&h, if seen[n - 1] == "advance" { json!([["done", "true"]]) } else { route(&seen[n - 1]) }); }
    assert_eq!(seen[..4], ["examine", "think", "predict", "edit"], "the stages in order: {seen:?}");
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
    say(&h, "Reactor-1-4", json!([["Chat:main", "sleep", "600", ""]]));
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "asleep");
    h.write("Reactor:1", "unanswered", json!([{"eid": "m1", "text": "hi"}]), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-5"), "a message wakes it: the next turn starts at think");
}

#[test]
fn advance_with_seconds_puts_the_reactor_to_sleep_by_the_same_write_as_the_edit_sleep() {
    let h = host();
    continuous(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"members": []})), "person");
    to_edit_c(&h);
    for i in 4..=5 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-6", json!([["nothing to do", "false", "3600"]]));
    assert_eq!(mist(&h), "", "three arguments are an advance");
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "asleep: no next turn is asked");
    assert_eq!(h.get("Reactor:1", "sleep_for"), json!(3600), "the same sleep_for the edit call writes");
    h.write("Reactor:1", "sleep_at", json!(1.0), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-7"), "when the seconds have passed the next turn starts");
}

#[test]
fn advance_of_two_arguments_rests_with_no_seconds_as_before() {
    let h = host();
    continuous(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"members": []})), "person");
    to_edit_c(&h);
    for i in 4..=5 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-6", json!([["nothing to do", "false"]]));
    assert_eq!(h.get("Reactor:1", "open"), J::Null);
    assert_eq!(h.get("Reactor:1", "sleep_for"), J::Null, "no seconds: it rests until what it is shown changes");
}

#[test]
fn the_seconds_of_an_advance_are_a_number_above_zero() {
    for bad in ["soon", "0", "-5"] {
        let h = host();
        continuous(&h);
        h.born("membrane::Chat:main", "Thing", props(json!({"members": []})), "person");
        to_edit_c(&h);
        for i in 4..=5 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
        say(&h, "Reactor-1-6", json!([["nothing to do", "false", bad]]));
        assert!(mist(&h).contains("number above zero"), "{bad}: {}", mist(&h));
        assert_eq!(h.get("Reactor:1", "sleep_for"), J::Null, "{bad}: a refused answer sleeps nothing");
    }
}

fn chat_to_rest(h: &Host) {
    for _ in 0..20 {
        if open_of(h).is_null() { return; }
        let st = sname(h);
        let a = match st.as_str().unwrap_or("") { "advance" => json!([["nothing to do", "false", "3600"]]), "chat" => json!("ok"), _ => json!([]) };
        answer(h, a);
    }
    panic!("the chat did not come to rest: {}", sname(h));
}
fn person_writes_via(h: &Host, id: &str, via: &str) {
    let m = format!("membrane::Chat:main:message:{id}");
    h.born(&m, "Chat", props(json!({"text": id, "at": now(), "via": via})), "person");
    h.write("membrane::Chat:main", "waiting", json!([m]), "person");
    h.write("membrane::Chat:main", "last_person", json!(m), "person");
    h.pump();
}

#[test]
fn a_person_message_of_any_via_ends_a_sleep_of_an_hour_at_once_and_a_voice_is_one() {
    for via in ["chat", "voice", "web-voice"] {
        let h = chat_reactor();
        chat_to_rest(&h);
        assert_eq!(h.get("membrane::Chat:main", "sleep_for"), json!(3600), "{via}: asleep for an hour");
        assert!(open_of(&h).is_null(), "{via}: nothing is asked while it sleeps");
        person_writes_via(&h, "900-v", via);
        assert!(!open_of(&h).is_null(), "{via}: the message of the person starts the next turn within one tick");
    }
}

#[test]
fn the_reactors_own_post_does_not_end_a_sleep() {
    let h = chat_reactor();
    chat_to_rest(&h);
    let m = "membrane::Chat:main:message:901-own";
    h.born(m, "Chat", props(json!({"text": "a recap", "at": now(), "via": "reactor", "sent_by": "reactor"})), "person");
    h.pump();
    assert!(open_of(&h).is_null(), "its own post is not a person's message: it keeps sleeping");
}

#[test]
fn an_empty_edit_of_a_reactor_asked_all_the_time_is_taken() {
    let h = host();
    continuous(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([]));
    assert_eq!(mist(&h), "", "nothing is refused");
    assert_eq!(h.get("Reactor:1", "sname"), json!("learn"), "the round goes on: nothing was sent to fork");
}

#[test]
fn a_turn_that_wrote_nothing_rests_until_what_the_reactor_is_shown_changes() {
    let h = host();
    continuous(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"members": []})), "person");
    to_edit_c(&h);
    for i in 4..=5 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-6", json!([["nothing to do", "true"]]));
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "the turn wrote nothing: no next turn is asked");
    assert_eq!(h.get("Reactor:1", "sleep_for"), J::Null, "the rest has no seconds of its own");
    h.write("Reactor:1", "unanswered", json!([{"eid": "m1", "text": "hi"}]), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-7"), "a message of the person asks it again at think");
}

#[test]
fn a_turn_that_wrote_something_starts_the_next_at_once() {
    let h = host();
    continuous(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"members": []})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    to_edit_c(&h);
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5", ""]]));
    for i in 5..=6 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-7", json!([["wrote n", "true"]]));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-8"), "it did something: the next turn starts at think");
}

#[test]
fn a_fork_is_offered_only_entities_that_have_no_fork() {
    let h = host();
    staged(&h);
    h.born("Peer:local", "Peer", props(json!({"staged": true})), "person");
    h.pump();
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5", ""]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("fork"));
    assert!(h.get("Reactor:1", "ssug")[2].as_str().unwrap().contains("Thing:a"), "an entity with no fork is offered");
    say(&h, "Reactor-1-5", json!([["watch it", "local", "Thing:a", ""]]));
    let mut asked_fork_again = false;
    for i in 6..40 {
        let answer = match h.get("Reactor:1", "sname").as_str().unwrap_or("") { "edit" => json!([["Thing:a", "n", "6", ""]]), "advance" => json!([["a note", "false"]]), "think" => json!([["look", "", ""]]), "examine" => json!([["Thing:a", "", ""]]), "predict" => json!([["${'Thing:a'}['n'] == '99'", "600", "", ""]]), _ => json!([]) };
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
fn an_empty_list_is_taken_by_the_optional_functions() {
    let h = host();
    staged(&h);
    for (i, want) in [(1, "think"), (2, "predict"), (3, "edit"), (4, "learn"), (5, "advance")] {
        say(&h, &format!("Reactor-1-{i}"), if i <= 2 { route(if i == 1 { "examine" } else { "think" }) } else if i == 3 { route("predict") } else { json!([]) });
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
        for (i, st) in ["examine", "think", "predict"].iter().enumerate() { say(&h, &format!("Reactor-2-{}", i + 1), route(st)); }
        assert_eq!(h.get("Reactor:2", "sname"), json!("edit"));
        say(&h, "Reactor-2-4", json!([[e, p, v, ""]]));
        let m = h.get("Reactor:2", "smist").to_string();
        assert!(m.contains("only the chat"), "{e}.{p} by a worker is refused in words: {m}");
        assert!(h.get("membrane::Chat:main", "members").as_array().map_or(true, |a| a.is_empty()), "nothing reached the chat");
    }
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
        for st in ["examine", "think", "predict"] { answer(&h, route(st)); }
        answer(&h, json!([["Thing:a", "n", "5", ""]]));
        assert_eq!(h.get("membrane::Chat:main", "sname"), json!("fork"));
        let o = answer(&h, json!([["look into it", "", "", ""]]));
        assert_eq!(h.get(&format!("Reactor:fork-{}-0", o.as_str().unwrap()), "server"), json!(want), "{}", h.get("membrane::Chat:main", "smist"));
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
    for (i, st) in ["examine", "think", "predict"].iter().enumerate() { say(&h, &format!("Reactor-2-{}", i + 1), route(st)); }
    let why = "refused: no Process u1: members are the keys";
    let mut rid = 4;
    for _ in 0..2 {
        say(&h, &format!("Reactor-2-{rid}"), json!([["os::Processes:running", "members", "[\"os::Process:u1\"]", ""]]));
        h.refuse("Reactor:2", why.to_string());
        h.pump();
        rid += 1;
        // the next questions of the round (fork, learn, advance, ...) are answered with nothing
        while h.get("Reactor:2", "sname") != json!("edit") && h.get("ForkReport:w", "text") == J::Null && rid < 40 { say(&h, &format!("Reactor-2-{rid}"), route(&stage_of(&h, "Reactor:2"))); rid += 1; }
        if h.get("ForkReport:w", "text") != J::Null { break; }
        while h.get("Reactor:2", "sname") != json!("edit") && rid < 80 { say(&h, &format!("Reactor-2-{rid}"), route(&stage_of(&h, "Reactor:2"))); rid += 1; }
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
    say(&h, "Reactor-1-4", json!([["os::Processes:running", "members", "[\"os::Process:u1\"]", ""]]));
    h.refuse("Reactor:1", why.to_string());
    h.pump();
    let mut rid = 5;
    while h.get("Reactor:1", "sname") != json!("edit") && rid < 40 { say(&h, &format!("Reactor-1-{rid}"), route(&stage_of(&h, "Reactor:1"))); rid += 1; }
    say(&h, &format!("Reactor-1-{rid}"), json!([["os::Processes:running", "members", "[\"os::Process:u1\"]", ""]]));
    let m = mist(&h);
    assert!(m.contains("the same again") && m.contains(why), "the repeat is a refused answer that says so: {m}");
}

/// the repeat guard compares the target too: a refusal about one entity does not make a write to another entity "the same again"; and a repeat of the one-shot refusal says the way forward
#[test]
fn a_write_to_another_entity_is_not_the_same_again_and_a_one_shot_repeat_names_the_way_forward() {
    let h = host();
    staged(&h);
    h.born("Vm:os", "Vm", props(json!({"link": "up"})), "person");
    h.set_linked("os", true);
    h.feed_val("os::Processes:running", LinkVal::Props(props(json!({"members": []}))), 1.0);
    h.pump();
    to_edit(&h);
    let why = "refused: Process pwd1 has started: a Process is one-shot, its props are written before it runs";
    let a = json!([["os::Process:pwd1", "argv", "[\"pwd\"]", ""]]);
    let b = json!([["os::Process:pwd2", "argv", "[\"pwd\"]", ""]]);
    say(&h, "Reactor-1-4", a.clone());
    h.refuse("Reactor:1", why.to_string());
    h.pump();
    let mut rid = 5;
    while h.get("Reactor:1", "sname") != json!("edit") && rid < 40 { say(&h, &format!("Reactor-1-{rid}"), route(&stage_of(&h, "Reactor:1"))); rid += 1; }
    say(&h, &format!("Reactor-1-{rid}"), b.clone());
    rid += 1;
    while h.get("Reactor:1", "sname") != json!("edit") && rid < 40 { say(&h, &format!("Reactor-1-{rid}"), route(&stage_of(&h, "Reactor:1"))); rid += 1; }
    say(&h, &format!("Reactor-1-{rid}"), b.clone());
    let m = mist(&h);
    assert!(!m.contains("the same again"), "another entity is not the same again: {m}");
    // the write to the other entity is refused, with the words of that entity, and written again: the way forward is told
    h.refuse("Reactor:1", why.replace("pwd1", "pwd2"));
    h.pump();
    rid += 1;
    while h.get("Reactor:1", "sname") != json!("edit") && rid < 60 { say(&h, &format!("Reactor-1-{rid}"), route(&stage_of(&h, "Reactor:1"))); rid += 1; }
    say(&h, &format!("Reactor-1-{rid}"), b);
    let m = mist(&h);
    assert!(m.contains("the same again") && m.contains("a NEW key, all its props in one edit"), "the one-shot repeat names the way forward: {m}");
}

// ---- helpers of the chat tests ----
const CHAT: &str = "membrane--Chat-main";
fn chat_reactor() -> Host {
    let h = host();
    chat(&h);
    h.born("Peer:claude", "Peer", props(json!({"staged": true})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main", "server": "claude", "continuous": true, "parents": ["cls:error", "cls:Chat", "cls:reactor", ""]})), "person");
    h.pump();
    person_waits(&h);
    // the question asked before the message came is answered (an examine that read nothing): the next ask is the examine of the message
    answer(&h, json!([]));
    h
}
fn chat_mist(h: &Host) -> usize { h.get("membrane::Chat:main", "smist").as_array().map_or(0, |a| a.len()) }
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
fn sname(h: &Host) -> J { h.get("membrane::Chat:main", "sname") }
fn open_of(h: &Host) -> J { h.get("membrane::Chat:main", "open") }
/// answer the open question of the chat with `list` (a text is the plain words of `chat`)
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
fn nobody_waits(h: &Host) {
    h.write("membrane::Chat:main", "last_reply_at", json!(1.0e12), "person");
    h.write("membrane::Chat:main", "waiting", json!([]), "person");
    h.pump();
}
/// the chat is asked until its edit stage, answering the chat question first when a person waits
fn chat_to_edit(h: &Host) { for _ in 0..8 { if sname(h) == json!("edit") { break; } answer(h, if sname(h) == json!("chat") { json!("Hello.") } else { route(sname(h).as_str().unwrap_or("")) }); } }

// ---- the chat stage speaks in plain words (docs/reactor.md, "The chat stage") ----
fn replies(h: &Host) -> Vec<String> {
    h.get("membrane::Chat:main", "members").as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).filter(|x| x.contains("-r")).collect()).unwrap_or_default()
}
#[test]
fn a_person_waiting_makes_the_say_question_the_next_ask_and_the_round_goes_on_after_it() {
    let h = chat_reactor();
    answer(&h, json!([]));
    assert_eq!(sname(&h), json!("chat"), "a person waits: the next ask is the chat stage");
    answer(&h, json!("Hello, I am here."));
    assert_eq!(replies(&h).len(), 1, "one reply, made by the seat: {:?}", h.get("membrane::Chat:main", "members"));
    let r = replies(&h)[0].clone();
    assert_eq!(h.get(&r, "text"), json!("Hello, I am here."), "the words are posted as they are");
    assert_eq!(h.get(&r, "via"), json!("reactor"), "a reply to a person who waited is a normal reply");
    assert!(h.get("membrane::Chat:main", "recent").to_string().contains("Hello, I am here."), "and is in the conversation");
    assert_eq!(h.get(&r, "sent_by"), json!("reactor"));
    assert_eq!(h.get("membrane::Chat:main", "unanswered"), J::Null, "the person is answered");
    assert_eq!(sname(&h), json!("advance"), "after say the round goes on where it was");
}
#[test]
fn the_say_question_is_answered_in_text_and_names_what_the_round_started() {
    let h = chat_reactor();
    answer(&h, json!([]));
    let q = user(&h, &open_of(&h).as_str().unwrap().to_string());
    assert!(q.contains("Started this round: []"), "no job: an empty list: {q}");
    assert!(!q.contains("JSON list of argument lists"), "no list is asked for: {q}");
    assert!(h.get("membrane::Chat:main", "ssettings").get("schema").is_none(), "no schema for plain words");
}
#[test]
fn an_empty_say_is_refused_and_posts_nothing() {
    let h = chat_reactor();
    answer(&h, json!([]));
    answer(&h, json!("  "));
    assert_eq!(replies(&h).len(), 0, "nothing posted");
    assert_eq!(sname(&h), json!("chat"), "the person still waits");
    assert!(chat_mist(&h) > 0);
}
#[test]
fn two_messages_in_a_row_are_each_answered_by_one_say_and_the_replies_are_chained() {
    let h = chat_reactor();
    answer(&h, json!([]));
    answer(&h, json!("one"));
    person_writes(&h, "002-b", now() - 0.0001);
    answer(&h, json!([["noted", "true"]]));
    answer(&h, json!([]));
    assert_eq!(sname(&h), json!("chat"), "the second message is answered at the next question too");
    answer(&h, json!("two"));
    let rs = replies(&h);
    assert_eq!(rs.len(), 2, "{rs:?}");
    assert_eq!(h.get(&rs[0], "text"), json!("one"));
    assert_eq!(h.get(&rs[1], "text"), json!("two"));
    assert_eq!(h.get(&rs[0], "next"), json!(rs[1]), "the chain follows the replies");
}
#[test]
fn the_edit_stage_cannot_write_the_chat_and_says_the_say_question_is_how_to_speak() {
    let h = chat_reactor();
    answer(&h, json!([]));
    answer(&h, json!("hi"));
    chat_to_edit(&h);
    let m = "membrane::Chat:main:message:9-r9";
    answer(&h, json!([[m, "text", "hello"], ["Chat:main", "members", format!("[\"{m}\"]")]]));
    assert_eq!(h.get(m, "text"), J::Null, "nothing was written");
    assert!(mist(&h).contains("chat") || chat_mist(&h) > 0, "refused in words");
}

// ---- the chat stage may be answered by another model (docs/reactor.md, "The model slot of each part") ----
fn asked_of(h: &Host) -> String { h.get(&format!("membrane::LlmRequest:{}", open_of(h).as_str().unwrap()), "server").as_str().unwrap_or("").to_string() }
fn answer_ns(h: &Host, list: J) { let o = open_of(h); let ns = asked_of(h); say_ns(h, &ns, o.as_str().unwrap(), list); }
fn haiku(h: &Host) { h.born("Peer:haiku", "Peer", props(json!({})), "person"); h.write("membrane::Chat:main", "chat_server", json!("haiku"), "person"); h.pump(); }
#[test]
fn only_the_say_question_goes_to_the_chat_server_and_the_round_resumes_on_the_server() {
    let h = chat_reactor();
    haiku(&h);
    assert_eq!(asked_of(&h), "claude", "the open think question was asked before");
    answer_ns(&h, json!([]));
    assert_eq!(sname(&h), json!("chat"));
    assert_eq!(asked_of(&h), "haiku", "the person's words are asked of the chat server");
    answer_ns(&h, json!("Hello from haiku."));
    assert_eq!(sname(&h), json!("advance"), "after say the round goes on where it was");
    assert_eq!(asked_of(&h), "claude", "the interrupted stage resumes on the server");
    assert_eq!(replies(&h).len(), 1);
}
#[test]
fn without_a_chat_server_the_say_question_goes_to_the_server() {
    let h = chat_reactor();
    answer_ns(&h, json!([]));
    assert_eq!(sname(&h), json!("chat"));
    assert_eq!(asked_of(&h), "claude");
}
#[test]
fn a_chat_server_that_is_not_there_leaves_the_person_answered_by_the_server() {
    let h = chat_reactor();
    h.write("membrane::Chat:main", "chat_server", json!("gone"), "person");
    h.pump();
    answer_ns(&h, json!([]));
    assert_eq!(sname(&h), json!("chat"));
    assert_eq!(asked_of(&h), "claude", "no peer of that name: the server answers");
}

#[test]
fn a_reply_and_a_message_of_the_person_in_one_round_both_stay_in_the_chain() {
    let h = chat_reactor();
    answer(&h, json!([]));
    assert_eq!(sname(&h), json!("chat"));
    let o = open_of(&h);
    let rid = o.as_str().unwrap();
    let mut reply = Map::new();
    reply.insert("state".into(), json!("done")); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!("stop"));
    h.feed_val(&format!("claude::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.feed_val(&format!("claude::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": "reply one"}))), 1.0);
    let m = "membrane::Chat:main:message:002-b";
    h.born(m, "Chat", props(json!({"text": "again", "at": now() - 0.0001, "via": "chat"})), "person");
    h.write("membrane::Chat:main", "waiting", json!([m]), "person");
    h.write("membrane::Chat:main", "last_person", json!(m), "person");
    h.pump();
    let rs = replies(&h);
    assert_eq!(rs.len(), 1, "the reply is made");
    assert_eq!(h.get("membrane::Chat:main", "unanswered").as_array().map(|a| a.len()), Some(1), "the new message still waits");
}

fn fail_ns(h: &Host, ns: &str, rid: &str, why: &str) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!("error")); reply.insert("error".into(), json!(why));
    h.feed_val(&format!("{ns}::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.pump();
}
#[test]
fn a_say_the_chat_server_fails_is_asked_once_of_the_server_and_the_failure_is_recorded() {
    let h = chat_reactor();
    haiku(&h);
    answer_ns(&h, json!([]));
    assert_eq!(asked_of(&h), "haiku");
    let o = open_of(&h);
    fail_ns(&h, "haiku", o.as_str().unwrap(), "you have hit your limit");
    assert_eq!(sname(&h), json!("chat"), "the person is still owed the answer");
    assert_eq!(asked_of(&h), "claude", "asked once more, of the server");
    assert_ne!(open_of(&h), o);
    let f = h.get("membrane::Chat:main", "say_failed");
    assert_eq!(f["peer"], json!("haiku"), "{f}");
    assert!(f["error"].as_str().unwrap_or("").contains("hit your limit"), "{f}");
    answer_ns(&h, json!("Hello from the server."));
    assert_eq!(replies(&h).len(), 1, "the person got the answer");
    // the next say goes to the chat server again: nothing was switched off
    person_writes(&h, "003-c", now() - 0.0001);
    for _ in 0..8 { if sname(&h) == json!("chat") { break; } answer_ns(&h, ans_for(&h)); }
    assert_eq!(sname(&h), json!("chat"));
    assert_eq!(asked_of(&h), "haiku", "no sticky state");
}

// ---- the chat says nothing when nobody waits and nothing it started for the person has come back ----
fn child_result(h: &Host, k: &str) {
    let r = format!("ForkReport:{}", k.trim_start_matches("Reactor:"));
    h.born(&r, "ForkReport", props(json!({"text": "an answer of the child"})), "person");
    h.write("membrane::Chat:main", "sforks", json!([{"k": k, "r": r, "j": "a job", "m": "claude"}]), "person");
    h.pump();
}
#[test]
fn the_note_of_a_think_child_is_not_a_reason_to_speak_to_nobody() {
    let h = chat_reactor();
    nobody_waits(&h);
    answer(&h, json!([]));
    child_result(&h, "Reactor:think-membrane--Chat-main-1-1");
    for _ in 0..3 { if sname(&h) == json!("chat") { break; } answer(&h, json!([])); }
    assert_ne!(sname(&h), json!("chat"), "nobody waits and a think child is not something the person asked for");
    assert_eq!(replies(&h).len(), 0, "nothing was posted");
}
#[test]
fn the_result_of_the_learn_taps_child_never_asks_the_chat_stage_and_never_posts() {
    // live 2026-12-25 (Memo, r377 to r381): the seat starts a learn child after every round; its result used to make the chat due, and the account it posted started the next round
    let h = chat_reactor();
    nobody_waits(&h);
    answer(&h, json!([]));
    child_result(&h, "Reactor:learn-membrane--Chat-main-1");
    for _ in 0..6 { if open_of(&h).is_null() { break; } assert_ne!(sname(&h), json!("chat"), "a learn child came back and nobody waits"); answer(&h, if sname(&h) == json!("advance") { json!([["noted", "true"]]) } else { json!([]) }); }
    assert!(replies(&h).is_empty(), "nothing was posted: {:?}", replies(&h));
}
#[test]
fn the_result_of_a_fork_the_chat_started_does_not_ask_the_chat_stage_by_itself() {
    let h = chat_reactor();
    nobody_waits(&h);
    answer(&h, json!([]));
    child_result(&h, "Reactor:fork-1");
    for _ in 0..4 { if open_of(&h).is_null() { break; } assert_ne!(sname(&h), json!("chat"), "nobody waits and the model routed nothing to chat: no report is demanded"); answer(&h, if sname(&h) == json!("advance") { json!([["noted", "true"]]) } else { json!([]) }); }
    assert!(replies(&h).is_empty(), "nothing was posted: {:?}", replies(&h));
}
#[test]
fn a_round_that_wrote_something_with_nobody_waiting_and_nothing_routed_to_chat_does_not_ask_it() {
    let h = chat_reactor();
    nobody_waits(&h);
    answer(&h, json!([["Thing:a", "", "edit"]]));
    answer(&h, json!([["Thing:a", "n", "5", ""]]));
    for _ in 0..8 { if open_of(&h).is_null() { break; } assert_ne!(sname(&h), json!("chat"), "the seat does not demand an account of a round"); answer(&h, if sname(&h) == json!("advance") { json!([["noted", "true"]]) } else { json!([]) }); }
    assert!(replies(&h).is_empty(), "nothing was posted: {:?}", replies(&h));
}
#[test]
fn what_the_model_routes_to_chat_with_nobody_waiting_is_asked_and_posted() {
    let h = chat_reactor();
    nobody_waits(&h);
    answer(&h, json!([["Thing:a", "", "chat"]]));
    assert_eq!(sname(&h), json!("chat"), "the model chose to speak");
    answer(&h, json!("Thing a is there."));
    assert_eq!(replies(&h).len(), 1, "its words are posted: {:?}", replies(&h));
}
#[test]
fn an_empty_chat_answer_with_nobody_waiting_is_accepted_posts_nothing_and_is_not_asked_again() {
    let h = chat_reactor();
    nobody_waits(&h);
    answer(&h, json!([["Thing:a", "", "chat"]]));
    assert_eq!(sname(&h), json!("chat"));
    answer(&h, json!(""));
    assert_eq!(chat_mist(&h), 0, "an empty answer is not refused: {}", h.get("membrane::Chat:main", "smist"));
    assert!(replies(&h).is_empty(), "nothing was posted");
    assert_ne!(sname(&h), json!("chat"), "and it is not asked again");
}
#[test]
fn an_empty_chat_answer_with_a_person_waiting_is_refused_as_before() {
    let h = chat_reactor();
    for _ in 0..6 { if sname(&h) == json!("chat") { break; } answer(&h, json!([])); }
    assert_eq!(sname(&h), json!("chat"), "a person waits: an answer is owed");
    answer(&h, json!(""));
    assert!(chat_mist(&h) > 0, "refused: {}", h.get("membrane::Chat:main", "smist"));
}

// ---- the predict question teaches the form that works (docs/reactor.md, "Predict") ----
fn to_predict(h: &Host) { say(h, "Reactor-1-1", json!([["Thing:a", "", ""]])); say(h, "Reactor-1-2", json!([["look", "", ""]])); assert_eq!(h.get("Reactor:1", "sname"), json!("predict")); }
#[test]
fn a_condition_that_names_an_entity_with_a_hyphen_in_its_key_settles() {
    let h = host();
    h.born("Thing:uname-a", "Thing", props(json!({"stdout": "Linux"})), "person");
    h.born("Prediction:p1", "Prediction", props(json!({"owner": "Reactor:1", "when": "${'Thing:uname-a'}['stdout'] == 'Linux'", "by": 4102444800.0, "if_true": "", "if_late": ""})), "person");
    h.pump();
    assert_eq!(h.get("Prediction:p1", "state"), json!("hit"));
}
#[test]
fn the_example_the_predict_question_shows_is_taken_by_the_loader_and_settles() {
    let h = host();
    staged(&h);
    to_predict(&h);
    let ex: J = serde_json::from_str(&format!("[{}]", h.get("Reactor:1", "allstages")[2][4].as_str().unwrap())).unwrap();
    h.born("Thing:a", "Thing", props(json!({"n": "5"})), "person");
    h.pump();
    say(&h, "Reactor-1-3", ex.clone());
    assert_eq!(mist(&h), "", "the example is not refused");
    let ps: Vec<String> = (0..ex.as_array().unwrap().len()).map(|i| format!("Prediction:Reactor-1-3-{i}")).collect();
    for p in &ps { assert!(h.exists(p), "{p} was made"); }
    assert_eq!(h.get(&ps[0], "state"), json!("hit"), "the example condition reads the graph and holds");
    assert_eq!(h.get("Memory:color", "text"), json!("five"), "its branch ran: {}", h.get(&ps[0], "result"));
    for p in &ps { assert!(h.get(p, "state") != J::Null); }
}
/// a condition that names a property the entity does not have can never become true: it is refused in words with the properties the entity has, not left to settle `miss` for ever (docs/reactor.md, "A prediction names a property that is there")
#[test]
fn a_prediction_naming_a_property_the_entity_does_not_have_is_refused_with_the_properties_it_has() {
    let h = host();
    staged(&h);
    h.born("Vm:peerx", "Vm", props(json!({"link": "up"})), "person");
    h.pump();
    to_predict(&h);
    say(&h, "Reactor-1-3", json!([["${'Vm:peerx'}['up'] == 'true'", "600", "", ""]]));
    let m = mist(&h);
    assert!(m.contains("up") && m.contains("Vm:peerx") && m.contains("link"), "the refusal names the property and the ones there are: {m}");
    assert!(!h.exists("Prediction:Reactor-1-3-0"), "nothing was made");
}
#[test]
fn a_prediction_naming_a_property_the_entity_has_is_taken() {
    let h = host();
    staged(&h);
    h.born("Vm:peerx", "Vm", props(json!({"link": "up"})), "person");
    h.pump();
    to_predict(&h);
    say(&h, "Reactor-1-3", json!([["${'Vm:peerx'}['link'] == 'up'", "600", "", ""]]));
    assert_eq!(mist(&h), "", "taken");
    assert!(h.exists("Prediction:Reactor-1-3-0"));
}
/// an entity of a peer shows the properties it has now (a Process has no `output` before it ran): not checked
#[test]
fn a_prediction_about_an_entity_of_a_peer_is_not_checked_for_its_properties() {
    let h = host();
    staged(&h);
    to_predict(&h);
    say(&h, "Reactor-1-3", json!([["${'os::Process:p1'}['output'] != None", "600", "", ""]]));
    assert_eq!(mist(&h), "", "taken");
}
/// a promise is a Prediction (docs/reactor.md, "A promise is a Prediction"): written in the turn, it settles `miss` on its own when the time passes and the next question shows it
#[test]
fn a_promise_written_as_a_prediction_that_is_not_kept_settles_miss_and_the_next_question_shows_it() {
    let h = host();
    staged(&h);
    to_predict(&h);
    say(&h, "Reactor-1-3", json!([["${'Thing:a'}['n'] == '99'", "600", "", ""]]));
    assert_eq!(mist(&h), "", "the promise is taken");
    let p = "Prediction:Reactor-1-3-0";
    assert!(h.exists(p), "the promise is a Prediction");
    assert_eq!(h.get(p, "state"), json!("open"), "while its time has not passed it is open");
    h.write(p, "by", json!(1.0), "person");
    h.pump();
    assert_eq!(h.get(p, "state"), json!("miss"), "the promise was not kept: it settled miss on its own");
    say(&h, "Reactor-1-4", json!([]));
    let q = user(&h, "Reactor-1-5");
    assert!(q.contains("Thing:a") && q.contains("miss"), "the next question shows the unkept promise: {q}");
}
#[test]
fn a_condition_that_is_not_an_expression_is_refused_and_the_refusal_shows_the_form_that_works() {
    let h = host();
    staged(&h);
    to_predict(&h);
    say(&h, "Reactor-1-3", json!([["Examine the current state of the system", "600", "", ""]]));
    assert!(!h.exists("Prediction:Reactor-1-3-0"), "nothing was made");
    assert!(mist(&h).contains("${'"), "the refusal names the entity form: {}", mist(&h));
}
#[test]
fn a_bare_reference_with_a_hyphen_in_the_key_is_refused_and_the_refusal_shows_the_form_that_works() {
    let h = host();
    staged(&h);
    to_predict(&h);
    say(&h, "Reactor-1-3", json!([["Thing:uname-a.stdout == 'Linux'", "600", "", ""]]));
    assert!(!h.exists("Prediction:Reactor-1-3-0"), "nothing was made");
    assert!(mist(&h).contains("${'"), "the refusal names the entity form: {}", mist(&h));
}

#[test]
fn a_say_asked_of_a_peer_that_is_no_longer_the_say_peer_is_asked_again_of_the_current_one_at_once() {
    let h = chat_reactor();
    haiku(&h);
    answer_ns(&h, json!([]));
    assert_eq!(sname(&h), json!("chat"));
    assert_eq!(asked_of(&h), "haiku");
    let o = open_of(&h);
    h.write("membrane::Chat:main", "chat_server", json!("claude"), "person");
    h.pump();
    assert_ne!(open_of(&h), o, "the question that waits on the old peer is retired");
    assert_eq!(asked_of(&h), "claude", "and asked again of the current slot, without waiting 120 seconds");
}

const STAGES: [&str; 7] = ["examine", "think", "predict", "edit", "fork", "learn", "advance"];
fn ans_for(h: &Host) -> J { match sname(h).as_str().unwrap_or("") { "advance" => json!([["noted", "true"]]), "edit" => json!([["Thing:a", "n", "5", ""]]), st => route(st) } }
/// a message arrives while stage `k` is open; the answer of that stage is taken; the next ask is `examine`, shown the message as its input (no `chat` first)
fn arrives_at(k: usize) {
    let h = chat_reactor();
    h.write("membrane::Chat:main", "last_reply_at", json!(1.0), "person");
    h.write("membrane::Chat:main", "waiting", json!([]), "person");
    h.pump();
    for i in 0..k { assert_eq!(sname(&h), json!(STAGES[i])); answer(&h, ans_for(&h)); }
    assert_eq!(sname(&h), json!(STAGES[k]));
    person_writes(&h, "001-a", now());
    answer(&h, ans_for(&h));
    assert_eq!(sname(&h), json!("examine"), "stage {k}: the next ask is examine, not say");
    let q = user(&h, open_of(&h).as_str().unwrap());
    assert_eq!(q.matches("The person: 001-a").count(), 1, "stage {k}: examine is shown the message once: {q}");
    answer(&h, json!([["Thing:a", "", "chat"]]));
    assert_eq!(sname(&h), json!("chat"), "stage {k}: what examine sent to say is answered");
    answer(&h, json!("let me do that now"));
    assert_eq!(replies(&h).len(), 1);
    assert!(!user(&h, open_of(&h).as_str().unwrap()).contains("The person: 001-a"), "stage {k}: the message is shown to examine once");
}
#[test] fn a_message_arriving_at_examine_jumps_to_examine() { arrives_at(0); }
#[test] fn a_message_arriving_at_think_jumps_to_examine() { arrives_at(1); }
#[test] fn a_message_arriving_at_predict_jumps_to_examine() { arrives_at(2); }
#[test] fn a_message_arriving_at_edit_jumps_to_examine() { arrives_at(3); }
#[test] fn a_message_arriving_at_fork_jumps_to_examine() { arrives_at(4); }
#[test] fn a_message_arriving_at_learn_jumps_to_examine() { arrives_at(5); }
#[test] fn a_message_arriving_at_advance_jumps_to_examine() { arrives_at(6); }
#[test]
fn two_messages_in_a_row_are_each_shown_to_examine_once() {
    let h = chat_reactor();
    answer(&h, json!([["Thing:a", "", "chat"]]));
    answer(&h, json!("one"));
    person_writes(&h, "002-b", now());
    answer(&h, json!([["noted", "false"]]));
    assert_eq!(sname(&h), json!("examine"));
    let q = user(&h, open_of(&h).as_str().unwrap());
    assert!(q.contains("The person: 002-b") && q.matches("The person: ").count() == 1, "only the new message: {q}");
    assert_eq!(replies(&h).len(), 1);
}

// ---- routing: a call may name the stage that gets its result (docs/stage-machine.md, slice 1) ----
#[test]
fn an_examine_call_that_names_edit_is_the_input_of_edit_alone() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", "edit"]]));
    assert_eq!(asked(&h), json!("edit"), "think and predict had nothing sent");
    let ed = user(&h, "Reactor-1-2");
    assert!(ed.contains("Input:") && ed.contains("Thing:a: n"), "edit is shown it as its input: {ed}");
    say(&h, "Reactor-1-2", json!([]));
    assert!(!user(&h, "Reactor-1-3").contains("Input:"), "the input is gone once edit is answered");
}
#[test]
fn a_target_that_is_not_in_the_list_is_refused_and_the_refusal_names_the_list() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", "examine"]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("think"), "refused answers apply nothing and the cycle goes on");
    assert!(mist(&h).contains("think, predict, edit"), "the list is told: {}", mist(&h));
}
#[test]
fn a_think_call_with_no_target_is_in_the_log_every_later_stage_reads() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
    say(&h, "Reactor-1-2", json!([["the plain topic", "", ""]]));
    let q = user(&h, "Reactor-1-3");
    assert!(q.contains("the plain topic") && !q.contains("Input:"), "as today: {q}");
}
#[test]
fn a_think_call_that_names_edit_is_the_input_of_edit() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
    say(&h, "Reactor-1-2", json!([["the uname topic", "", "edit"]]));
    assert_eq!(asked(&h), json!("edit"), "predict had nothing sent");
    let ed = user(&h, "Reactor-1-3");
    assert!(ed.contains("Input:") && ed.contains("the uname topic"), "{ed}");
}
// ---- routing: a stage nothing was sent to is skipped, none is forced (docs/stage-machine.md, slice 2) ----
fn asked(h: &Host) -> J { h.get("Reactor:1", "sname") }
#[test]
fn a_think_of_nothing_sends_nothing_so_only_advance_is_asked() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([]));
    assert_eq!(asked(&h), json!("advance"), "no stage was fed and the round did nothing");
}
#[test]
fn an_examine_call_with_no_target_sends_to_think_and_a_think_call_to_predict() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
    assert_eq!(asked(&h), json!("think"));
    say(&h, "Reactor-1-2", json!([["a topic", "", ""]]));
    assert_eq!(asked(&h), json!("predict"));
    say(&h, "Reactor-1-3", json!([]));
    assert_eq!(asked(&h), json!("learn"), "edit had nothing sent, and the round did something");
    say(&h, "Reactor-1-4", json!([]));
    assert_eq!(asked(&h), json!("advance"));
}
#[test]
fn a_think_that_made_no_call_does_not_feed_predict() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
    say(&h, "Reactor-1-2", json!([]));
    assert_eq!(asked(&h), json!("learn"), "predict was sent nothing, the examine made a call");
}
#[test]
fn a_predict_call_sends_to_edit_and_an_edit_call_sends_to_fork() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
    say(&h, "Reactor-1-2", json!([["a topic", "", ""]]));
    say(&h, "Reactor-1-3", json!([["${'Thing:a'}['n'] == '5'", "60", "", ""]]));
    assert_eq!(asked(&h), json!("edit"));
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5", ""]]));
    assert_eq!(asked(&h), json!("fork"));
    say(&h, "Reactor-1-5", json!([]));
    assert_ne!(asked(&h), json!("fork"));
}
#[test]
fn a_refused_examine_goes_on_to_the_default_stage_as_before() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!({"reply": ["x"]}));
    assert_eq!(asked(&h), json!("think"));
}

// ---- routing: the table of stages is the entities `Stage:<name>` (docs/stage-machine.md, slice 3) ----
#[test]
fn the_table_is_the_stage_entities_and_a_changed_default_changes_where_a_call_goes() {
    let h = host();
    staged(&h);
    assert_eq!(h.get("Stage:examine", "default"), json!("think"));
    h.write("Stage:examine", "default", json!("edit"), "person");
    h.pump();
    say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
    assert_eq!(asked(&h), json!("edit"), "the default of examine is read from its entity");
}
#[test]
fn a_table_in_which_a_stage_is_sent_nothing_is_refused_and_the_reactor_is_not_asked() {
    let h = host();
    staged(&h);
    assert_eq!(h.get("Reactor:1", "stable_bad"), J::Null);
    h.write("Stage:predict", "default", json!(""), "person");
    h.pump();
    let why = h.get("Reactor:1", "stable_bad");
    assert!(why.as_str().unwrap_or("").contains("`edit`"), "the stage is named: {why}");
    assert_eq!(h.get("Reactor:1", "sgo"), json!(false), "not asked while the table is refused");
    h.write("Stage:predict", "default", json!("edit"), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "stable_bad"), J::Null, "a table that feeds every stage is taken");
}
#[test]
fn a_default_that_is_not_one_of_the_exits_is_refused() {
    let h = host();
    staged(&h);
    h.write("Stage:fork", "default", json!("chat"), "person");
    h.pump();
    assert!(h.get("Reactor:1", "stable_bad").as_str().unwrap_or("").contains("`chat`"), "{}", h.get("Reactor:1", "stable_bad"));
}
#[test]
fn the_question_prints_the_exits_of_the_table_with_their_purposes_and_a_changed_purpose_changes_every_place() {
    let h = host();
    staged(&h);
    let exits = h.get("Stage:think", "exits");
    let line = |h: &Host| user(h, "Reactor-1-1");
    for x in exits.as_array().unwrap() {
        let n = x.as_str().unwrap();
        let p = h.get(&format!("Stage:{n}"), "purpose");
        assert!(line(&h).contains(&format!("{n} ({})", p.as_str().unwrap())), "exit {n} with its purpose: {}", line(&h));
    }
    let h = host();
    h.write("Stage:predict", "purpose", json!("a purpose written by the test"), "person");
    h.pump();
    staged(&h);
    assert!(line(&h).contains("predict (a purpose written by the test)"), "the routing argument");
    assert!(h.get("Reactor:1", "ssystem").as_str().unwrap().contains("predict: a purpose written by the test"), "the standing prompt");
    let c = chat_reactor();
    c.write("Stage:chat", "purpose", json!("a say purpose written by the test"), "person");
    c.pump();
    answer(&c, json!([]));
    assert!(user(&c, open_of(&c).as_str().unwrap()).contains("chat: a say purpose written by the test"), "the chat question carries the list");
}

// ---- routing: a call may name any later stage (the first slice's short lists were scaffolding) ----
#[test]
fn a_think_call_may_name_any_later_stage_and_its_input_reaches_it() {
    for (target, name) in [("predict", "predict"), ("fork", "fork"), ("learn", "learn")] {
        let h = host();
        staged(&h);
        say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
        say(&h, "Reactor-1-2", json!([["the topic for it", "", target]]));
        assert_eq!(asked(&h), json!(name), "{target}: the stage it was sent to is asked next, the ones between get nothing");
        assert!(user(&h, "Reactor-1-3").contains("Input:") && user(&h, "Reactor-1-3").contains("the topic for it"), "{target}: {}", user(&h, "Reactor-1-3"));
    }
}
#[test]
fn a_think_call_that_names_think_is_refused_with_the_list() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
    say(&h, "Reactor-1-2", json!([["a topic", "", "think"]]));
    assert!(mist(&h).contains("predict, edit"), "{}", mist(&h));
}

// ---- routing: edit and fork carry a target, and `chat` is a target (docs/stage-machine.md, slice 4) ----
#[test]
fn an_edit_call_that_names_learn_sends_what_it_wrote_to_learn_and_skips_fork() {
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5", "learn"]]));
    assert_eq!(h.get("Thing:a", "n"), json!("5"));
    assert_eq!(asked(&h), json!("learn"), "fork was sent nothing");
    assert!(user(&h, "Reactor-1-5").contains("Input:") && user(&h, "Reactor-1-5").contains("wrote Thing:a.n = 5"), "{}", user(&h, "Reactor-1-5"));
}
#[test]
fn an_edit_target_that_is_not_in_the_list_is_refused_and_nothing_is_written() {
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5", "predict"]]));
    assert_eq!(h.get("Thing:a", "n"), json!(1), "nothing was written");
    assert!(mist(&h).contains("fork, hold, release, learn, advance, chat"), "{}", mist(&h));
}
#[test]
fn what_an_edit_routes_to_say_is_the_input_of_say_and_say_is_asked_next() {
    let h = chat_reactor();
    nobody_waits(&h);
    chat_to_edit(&h);
    answer(&h, json!([["Thing:a", "n", "5", "chat"]]));
    assert_eq!(sname(&h), json!("chat"), "something was routed to say");
    let q = user(&h, open_of(&h).as_str().unwrap());
    assert!(q.contains("Input:") && q.contains("wrote Thing:a.n = 5"), "{q}");
    answer(&h, json!("n is five now"));
    assert_eq!(replies(&h).len(), 1, "the words were posted");
    assert_eq!(h.get("membrane::Chat:main", "sinput"), json!({}), "the input of say is gone once it is answered");
    let r = replies(&h)[0].clone();
    assert_eq!(h.get(&r, "via"), json!("account"), "a reply made when nobody waited is an account");
    assert!(!h.get("membrane::Chat:main", "recent").to_string().contains("n is five now"), "the conversation view leaves accounts out");
}
// ---- the say question does not wear the function's name, so the answer does not begin with it ----
#[test]
fn the_say_question_does_not_wear_the_function_name_as_a_heading() {
    let h = chat_reactor();
    answer(&h, json!([]));
    assert_eq!(sname(&h), json!("chat"), "a person waits: say is asked");
    let q = user(&h, open_of(&h).as_str().unwrap());
    assert!(!q.contains("`chat`"), "the question does not head itself with the function's name: {q}");
}

#[test]
fn the_say_question_keeps_the_conversation_apart_from_what_the_seat_knows() {
    let h = chat_reactor();
    answer(&h, json!([]));
    assert_eq!(sname(&h), json!("chat"));
    let q = user(&h, open_of(&h).as_str().unwrap());
    let (inside, rest) = q.split_once("The conversation, oldest first:").unwrap_or_else(|| panic!("no conversation block: {q}"));
    assert!(inside.contains("Inside the seat") && inside.contains("Started this round:") && inside.contains("Your stages:"), "{q}");
    let convo = rest.split("\n\n").next().unwrap();
    assert!(convo.lines().skip(1).all(|l| l.trim_start().starts_with("person:") || l.trim_start().starts_with("reactor:")), "only turns: {convo}");
    assert!(!convo.contains("Started this round") && !convo.contains("Predictions") && !convo.contains("This turn so far"), "{convo}");
    assert!(!inside.contains("Last turns:"), "{q}");
}

// ---- the task line (one template) and what was written this round (docs/reactor.md) ----
#[test]
fn every_stage_question_carries_the_task_line_once_and_it_comes_from_the_template() {
    let h = host();
    staged(&h);
    let t = h.get("Reactor:1", "stask").as_str().unwrap().to_string();
    assert!(!t.is_empty());
    for r in ["Reactor-1-1"] {
        assert_eq!(user(&h, r).matches(&t).count(), 1, "{}", user(&h, r));
    }
    let c = chat_reactor();
    answer(&c, json!([]));
    let ct = c.get("membrane::Chat:main", "stask").as_str().unwrap().to_string();
    assert_eq!(user(&c, open_of(&c).as_str().unwrap()).matches(&ct).count(), 1, "say question");
}
#[test]
fn the_say_question_lists_what_the_round_wrote_or_says_nothing_was() {
    let h = chat_reactor();
    answer(&h, json!([]));
    assert!(user(&h, open_of(&h).as_str().unwrap()).contains("You wrote nothing this round."));
    let h = chat_reactor();
    nobody_waits(&h);
    chat_to_edit(&h);
    answer(&h, json!([["Thing:a", "n", "5", "chat"]]));
    let q = user(&h, open_of(&h).as_str().unwrap());
    assert!(q.contains("What you wrote this round: ") && q.contains("Thing:a: ") && q.contains("n = 5"), "{q}");
    assert!(!q.contains("You wrote nothing this round."), "{q}");
}

// ---- the entry is examine, and say is a target (docs/reactor.md, "The chat stage") ----
#[test]
fn a_message_of_the_person_is_the_input_of_examine_and_not_a_say() {
    let h = chat_reactor();
    assert_eq!(sname(&h), json!("examine"), "the first ask of a round with a person waiting");
    let q = user(&h, open_of(&h).as_str().unwrap());
    assert!(q.contains("Input:") && q.contains("The person: hello?"), "{q}");
}
#[test]
fn a_greeting_is_examine_then_say_then_advance_and_nothing_is_asked_for_nothing() {
    let h = chat_reactor();
    answer(&h, json!([]));
    assert_eq!(sname(&h), json!("chat"), "nothing took the message: the person is answered before the round ends");
    answer(&h, json!("Hello."));
    assert_eq!(replies(&h).len(), 1);
    assert_eq!(sname(&h), json!("advance"), "after say the round goes on where it was");
}
#[test]
fn examine_may_name_think_and_say_and_what_it_names_is_asked() {
    let h = chat_reactor();
    answer(&h, json!([["Thing:a", "", "think"]]));
    assert_eq!(sname(&h), json!("think"));
    let h = chat_reactor();
    answer(&h, json!([["Thing:a", "", "chat"]]));
    assert_eq!(sname(&h), json!("chat"));
    answer(&h, json!("Hello."));
    assert_eq!(replies(&h).len(), 1, "a message routed to say is answered");
}
#[test]
fn a_person_who_waits_is_answered_before_the_round_ends_whatever_the_round_did() {
    let h = chat_reactor();
    answer(&h, json!([["Thing:a", "", "edit"]]));
    for _ in 0..8 { if sname(&h) == json!("chat") || sname(&h) == json!("advance") { break; } answer(&h, ans_for(&h)); }
    assert_eq!(sname(&h), json!("chat"), "the round is about to end and the person has no answer: say comes before advance");
    answer(&h, json!("Done."));
    assert_eq!(sname(&h), json!("advance"));
}
#[test]
fn a_continuous_round_with_nobody_waiting_and_nothing_written_posts_no_account() {
    let h = chat_reactor();
    nobody_waits(&h);
    for _ in 0..3 {
        for _ in 0..12 {
            if open_of(&h).is_null() { break; }
            if sname(&h) == json!("chat") { answer(&h, json!("")); continue; }
            let a = if sname(&h) == json!("examine") { json!([["Thing:a", "", "chat"]]) } else if sname(&h) == json!("advance") { json!([["noted", "true"]]) } else { route(sname(&h).as_str().unwrap_or("")) };
            answer(&h, a);
            if sname(&h) == json!("examine") && h.get("membrane::Chat:main", "sround").as_i64().unwrap_or(0) > 0 { break; }
        }
    }
    assert!(replies(&h).is_empty(), "no account was posted: {:?}", replies(&h));
}
#[test]
fn what_examine_routes_to_say_after_the_round_wrote_something_is_still_said() {
    let h = chat_reactor();
    nobody_waits(&h);
    answer(&h, json!([["Thing:a", "", "edit"]]));
    answer(&h, json!([["Thing:a", "n", "5", "chat"]]));
    assert_eq!(sname(&h), json!("chat"));
}

// ---- examine answers what is asked and never dumps an entity (docs/reactor.md, "Examine (staged mode)") ----
/// the first question of a round (the examine) is answered with these calls, and the text of the next question is returned
fn examined(calls: J) -> (Host, String) {
    let h = host();
    staged(&h);
    h.born("Thing:big", "Thing", props(json!({"n": 1, "m": 0})), "person");
    h.pump();
    say(&h, "Reactor-1-1", calls);
    let q = user(&h, "Reactor-1-2");
    (h, q)
}
#[test]
fn an_examine_of_an_entity_with_no_question_gives_the_names_of_its_properties_and_no_values() {
    let (_h, q) = examined(json!([["Thing:big", "", "edit"]]));
    assert!(q.contains("Thing:big: m, n"), "{q}");
    assert!(!q.contains("n = 1") && !q.contains("m = 0"), "no values of a whole entity: {q}");
}
#[test]
fn the_bookkeeping_of_the_seat_is_not_offered_by_an_examine() {
    let (_h, q) = examined(json!([["Reactor:1", "", "edit"]]));
    assert!(q.contains("Reactor:1: ") && !q.contains("sinput") && !q.contains("asked_at") && !q.contains("boots"), "{q}");
}
#[test]
fn an_examine_of_entity_dot_property_gives_that_value_and_nothing_else() {
    let (h, q) = examined(json!([["Thing:big.n", "", "edit"]]));
    assert!(q.contains("Thing:big.n = 1"), "{q}");
    assert!(!q.contains("m = 0") && !q.contains("n, m"), "{q}");
    assert!(h.get("Reactor:1", "sforks").as_array().map(|a| a.is_empty()).unwrap_or(true), "no model was asked");
}
#[test]
fn an_examine_with_a_question_is_asked_of_a_child_that_is_given_the_data_and_the_answer_is_the_input_of_the_target() {
    let (h, _q) = examined(json!([["Thing:big", "what is n?", ""]]));
    let kid = "Reactor:think-Reactor-1-1-0";
    assert!(!h.get(kid, "open").is_null(), "a child was asked");
    let rid = h.get(kid, "open").as_str().unwrap().to_string();
    let kq = user(&h, &rid);
    assert!(kq.contains("n = 1") && kq.contains("what is n?"), "the child is given the data and the question: {kq}");
    say(&h, &rid, json!("n is one"));
    let o = h.get("Reactor:1", "open");
    say(&h, o.as_str().unwrap(), json!([]));
    let o = h.get("Reactor:1", "open");
    let q = user(&h, o.as_str().unwrap());
    assert!(q.contains("n is one"), "the answer is shown in a later question: {q}");
    assert!(!q.contains("n = 1"), "and the data is not: {q}");
}
#[test]
fn the_data_given_for_a_question_is_cut_where_the_context_of_the_peer_ends() {
    let h = host();
    h.born("Peer:claude", "Peer", props(json!({"staged": true, "context": 3000})), "person");
    h.born("Thing:big", "Thing", props(json!({"n": "x".repeat(40000)})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "returns": "text"})), "person");
    h.pump();
    say(&h, "Reactor-1-1", json!([["Thing:big", "what is n?", "edit"]]));
    let kid = "Reactor:think-Reactor-1-1-0";
    let rid = h.get(kid, "open").as_str().unwrap().to_string();
    let kq = user(&h, &rid);
    assert!(kq.len() < 3000 * 4, "{}", kq.len());
}

// ---- the question fits the peer (docs/reactor.md, "The question fits the model") ----
#[test]
fn a_question_longer_than_the_context_of_its_peer_even_without_its_input_is_not_sent_and_one_note_is_posted() {
    let h = host();
    chat(&h);
    h.born("Peer:claude", "Peer", props(json!({"staged": true, "context": 10})), "person");
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main", "server": "claude", "continuous": true, "parents": ["cls:error", "cls:Chat", "cls:reactor", ""]})), "person");
    h.pump();
    assert!(open_of(&h).is_null(), "the question does not fit the peer: it is not sent");
    let ms = h.get("membrane::Chat:main", "members");
    let ms = ms.as_array().cloned().unwrap_or_default();
    let notes: Vec<String> = ms.iter().filter(|m| h.get(m.as_str().unwrap(), "text").as_str().unwrap_or("").contains("too big")).map(|m| m.as_str().unwrap().to_string()).collect();
    assert_eq!(notes.len(), 1, "one note: {ms:?}");
    assert_eq!(h.get(&notes[0], "via"), json!("account"), "it answers nobody");
    h.pump();
    let again = h.get("membrane::Chat:main", "members").as_array().cloned().unwrap_or_default().len();
    assert_eq!(again, ms.len(), "once");
}
#[test]
fn a_question_over_the_context_of_its_peer_is_made_shorter_by_leaving_out_its_input_and_is_sent() {
    let small = { let h = host(); staged(&h); say(&h, "Reactor-1-1", json!([["Thing:a.n", "", "edit"]])); user(&h, "Reactor-1-2").len() };
    let h = host();
    h.born("Peer:claude", "Peer", props(json!({"staged": true, "context": (small + 4000) / 4})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": "x".repeat(20000)})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "returns": "text"})), "person");
    h.pump();
    say(&h, "Reactor-1-1", json!([["Thing:a.n", "", "edit"]]));
    let o = h.get("Reactor:1", "open");
    assert!(!o.is_null(), "the next question is sent");
    let q = user(&h, o.as_str().unwrap());
    assert!(!q.contains("xxxxxxxx") && q.len() < small + 2000, "the input was left out to fit: {}", q.len());
}

// ---- a lookup that has answered ends its round: the round rests, it does not start again at once (docs/reactor.md, "A round with no new data posts nothing") ----
#[test]
fn a_question_about_an_entity_that_is_answered_does_not_start_the_next_round_at_once() {
    let h = host();
    continuous(&h);
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    say(&h, "Reactor-1-1", json!([["Thing:a", "what is n?", ""]]));
    let kid = "Reactor:think-Reactor-1-1-0";
    let rid = h.get(kid, "open").as_str().unwrap().to_string();
    say(&h, &rid, json!("n is one"));
    for _ in 0..8 {
        let o = h.get("Reactor:1", "open");
        if o.is_null() { break; }
        let st = h.get("Reactor:1", "sname");
        say(&h, o.as_str().unwrap(), if st == json!("advance") { json!([["noted", "true"]]) } else { json!([]) });
    }
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "the round wrote nothing and what it asked is answered: it rests");
}
#[test]
fn the_same_question_about_the_same_entity_for_the_same_stage_is_asked_of_a_child_once() {
    let h = host();
    staged(&h);
    let call = json!([["Thing:a", "what is n?", "chat"]]);
    say(&h, "Reactor-1-1", call.clone());
    let rid = h.get("Reactor:think-Reactor-1-1-0", "open").as_str().unwrap().to_string();
    say(&h, &rid, json!("n is one"));
    // the round goes on to its end with advance false, and the next round starts at examine
    for _ in 0..6 {
        let o = h.get("Reactor:1", "open");
        if o.is_null() { break; }
        let st = h.get("Reactor:1", "sname");
        if st == json!("examine") { say(&h, o.as_str().unwrap(), call.clone()); break; }
        say(&h, o.as_str().unwrap(), if st == json!("advance") { json!([["keep going", "false"]]) } else { json!([]) });
    }
    let kids = h.get("Reactor:1", "sforks").as_array().map(|a| a.len()).unwrap_or(0);
    assert_eq!(kids, 1, "the question about that entity for that stage was asked once");
}
#[test]
fn the_last_line_of_the_say_question_is_the_message_of_the_person_as_it_was_written() {
    let h = chat_reactor();
    answer(&h, json!([]));
    assert_eq!(sname(&h), json!("chat"));
    let q = user(&h, open_of(&h).as_str().unwrap());
    assert_eq!(q.lines().last().unwrap(), "The person wrote: hello?", "{q}");
}

// ---- no leftovers: what was routed to say and not taken when the round's stages are done is dropped; a lookup whose child is gone is dropped at the start ----
#[test]
fn what_was_routed_to_say_and_nobody_waited_for_is_dropped_when_the_round_advances() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "what is n?", "chat"]]));
    let rid = h.get("Reactor:think-Reactor-1-1-0", "open").as_str().unwrap().to_string();
    say(&h, &rid, json!("n is one"));
    for _ in 0..6 {
        let o = h.get("Reactor:1", "open");
        if o.is_null() { break; }
        let st = h.get("Reactor:1", "sname");
        say(&h, o.as_str().unwrap(), if st == json!("advance") { json!([["keep going", "false"]]) } else { json!([]) });
        if st == json!("advance") { break; }
    }
    let inp = h.get("Reactor:1", "sinput");
    assert!(inp.get("chat").and_then(|v| v.as_array()).map(|a| a.is_empty()).unwrap_or(true), "nothing stays routed to say: {inp}");
    assert!(h.get("Reactor:1", "sforks").as_array().map(|a| a.is_empty()).unwrap_or(true), "no answered lookup stays");
}
#[test]
fn a_lookup_whose_child_is_gone_and_never_answered_is_dropped_when_the_seat_starts() {
    let h = host();
    staged(&h);
    h.write("Reactor:1", "sforks", json!([{"k": "Reactor:think-gone-0", "r": "ForkReport:think-gone-0", "j": "x: y", "m": "claude", "t": "chat"}]), "person");
    h.pump();
    cliffvm::host::boot_started(&h, &Map::new(), true);
    h.pump();
    assert!(h.get("Reactor:1", "sforks").as_array().map(|a| a.is_empty()).unwrap_or(true), "{}", h.get("Reactor:1", "sforks"));
}

// ---- a continuous reactor reacts to what changed: a round that ends with nothing to do does not start the next by itself (docs/reactor.md, "A continuous reactor waits only when it did nothing") ----
#[test]
fn a_round_that_ends_advance_false_with_nothing_to_do_does_not_start_the_next_one() {
    let h = host();
    continuous(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"members": []})), "person");
    to_edit_c(&h);
    for i in 4..=5 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-6", json!([["nothing to do", "false"]]));
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "nothing changed: nothing is asked");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "and it stays so");
    h.write("Reactor:1", "unanswered", json!([{"eid": "m1", "text": "hi"}]), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-7"), "one change starts one round");
}

// ---- the model is told what the seat reaches, from the peers that are linked now (docs/reactor.md, "Prompts") ----
#[test]
fn the_system_text_names_the_peers_that_are_linked_now_and_where_a_request_to_do_something_goes() {
    let h = host();
    staged(&h);
    let none = h.get("Reactor:1", "ssystem").as_str().unwrap().to_string();
    assert!(none.contains("No peer is linked"), "{none}");
    h.born("Vm:os", "Vm", props(json!({"link": "up"})), "person");
    h.born("Vm:fs", "Vm", props(json!({"link": "gone"})), "person");
    h.pump();
    let sys = h.get("Reactor:1", "ssystem").as_str().unwrap().to_string();
    assert!(sys.contains("Linked to you now: os ("), "only the peers that are up: {sys}");
    assert!(sys.contains("a request to do something goes to `edit`") && !sys.contains("argv"), "{sys}");
}
#[test]
fn the_edit_question_says_how_an_entity_is_made_changed_and_removed() {
    let h = host();
    staged(&h);
    to_edit(&h);
    let q = user(&h, "Reactor-1-4");
    assert!(q.contains("`retire` to `true`") && q.contains("os::Process:<key>"), "{q}");
}

// ---- the link is the live truth: a link stored `up` is not trusted at the start; a refused write is shown as refused (docs/reactor.md, "The peers the seat reaches") ----
#[test]
fn a_peer_link_stored_up_is_not_listed_after_the_seat_starts_until_the_peer_says_hello() {
    let h = host();
    staged(&h);
    h.born("Vm:os", "Vm", props(json!({"kind": "peer", "link": "up", "peer_name": "memo-os"})), "person");
    h.pump();
    assert!(h.get("Reactor:1", "sreach").as_str().unwrap().contains("os ("), "it is up now");
    let mut facts = Map::new(); facts.insert("peers".into(), json!([{"name": "memo-os", "ns": "os"}]));
    cliffvm::host::boot_started(&h, &facts, true);
    h.pump();
    assert_eq!(h.get("Vm:os", "link"), json!("gone"));
    assert!(h.get("Reactor:1", "sreach").as_str().unwrap().contains("No peer is linked"), "{}", h.get("Reactor:1", "sreach"));
    h.write("Vm:os", "link", json!("up"), "link:peer");
    h.pump();
    assert!(h.get("Reactor:1", "sreach").as_str().unwrap().contains("os ("), "up again at its hello");
}
#[test]
fn an_edit_of_a_peer_that_is_not_linked_is_refused_in_words_that_say_what_to_do() {
    let h = host();
    staged(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["os::Process:u1", "argv", "[\"uname\"]", ""]]));
    let e = h.get("Reactor:1", "serr").as_str().unwrap_or("").to_string();
    assert!(e.contains("not linked at this moment") && e.contains("Vm:os") && e.contains("nothing was written now"), "{e}");
}
#[test]
fn a_write_the_peer_refused_is_shown_to_say_as_refused() {
    let h = host();
    staged(&h);
    h.write("Thing:a", "refused", json!("os is not connected: nothing owns it"), "person");
    h.write("Reactor:1", "sedit", json!(["Thing:a"]), "person");
    h.pump();
    let t = h.get("Reactor:1", "swrotetext").as_str().unwrap_or("").to_string();
    assert!(t.contains("REFUSED, not done: os is not connected"), "{t}");
}
#[test]
fn a_write_of_the_round_that_is_not_there_now_is_shown_to_say_as_not_done() {
    let h = host();
    staged(&h);
    h.write("Reactor:1", "sedit", json!(["os::Process:uname-a"]), "person");
    h.pump();
    let t = h.get("Reactor:1", "swrotetext").as_str().unwrap_or("").to_string();
    assert!(t.contains("NOT THERE NOW") && t.contains("did not run"), "{t}");
}

// ---- how a program is run, taken from the page Help:os (docs/reactor.md, "Prompts") ----
fn help_os(h: &Host) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let text = std::fs::read_to_string(root.join("membrane/apps/barest.c1f/help/os.md")).unwrap();
    h.born("Help:os", "Help", props(json!({"text": text})), "person");
    h.pump();
}
#[test]
fn the_edit_question_carries_both_steps_of_running_a_program_as_the_page_help_os_writes_them() {
    let h = host();
    staged(&h);
    help_os(&h);
    to_edit(&h);
    let q = user(&h, "Reactor-1-4");
    for w in ["`created`: described, not running", "os::Processes:running", "To run `uname -a`, when `edit` asks you:", "write `members` of `os::Processes:running`", "Read what happened on the same entity:"] {
        assert!(q.contains(w), "{w}: {q}");
    }
}
#[test]
fn a_program_that_is_created_and_not_attached_is_shown_to_say_as_not_running() {
    let h = host();
    staged(&h);
    h.born("os::Process:uname-a", "Thing", props(json!({"argv": ["uname", "-a"], "status": "created"})), "person");
    h.write("Reactor:1", "sedit", json!(["os::Process:uname-a"]), "person");
    h.pump();
    let t = h.get("Reactor:1", "swrotetext").as_str().unwrap_or("").to_string();
    assert!(t.contains("CREATED, NOT RUNNING"), "{t}");
}
#[test]
fn a_question_about_a_process_of_the_os_peer_is_given_its_status_and_output() {
    let h = host();
    staged(&h);
    h.born("os::Process:u1", "Thing", props(json!({"status": "exited", "output": "Linux legion 6.8", "rc": 0})), "person");
    h.pump();
    say(&h, "Reactor-1-1", json!([["os::Process:u1", "what did it print?", ""]]));
    let rid = h.get("Reactor:think-Reactor-1-1-0", "open").as_str().unwrap().to_string();
    let kq = user(&h, &rid);
    assert!(kq.contains("status = exited") && kq.contains("output = Linux legion 6.8"), "{kq}");
}

// ---- one write per property per round: the answer of a stage and the next ask must not both rewrite the lookups (docs/reactor.md, "No leftovers") ----
#[test]
fn an_examine_that_asks_two_questions_one_for_the_next_stage_does_not_refuse_the_next_ask() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "what is n?", "think"], ["Thing:a", "what is m?", ""]]));
    assert_eq!(h.get("Reactor:1", "refused"), J::Null, "{}", h.get("Reactor:1", "refused"));
    assert!(!h.get("Reactor:1", "open").is_null(), "the next stage is asked");
    for i in 0..2 {
        let rid = h.get(&format!("Reactor:think-Reactor-1-1-{i}"), "open").as_str().unwrap().to_string();
        say(&h, &rid, json!("an answer"));
    }
    let o = h.get("Reactor:1", "open");
    say(&h, o.as_str().unwrap(), json!([]));
    assert_eq!(h.get("Reactor:1", "refused"), J::Null, "{}", h.get("Reactor:1", "refused"));
    assert!(!h.get("Reactor:1", "open").is_null(), "the round goes on");
}

// ---- say answers in sentences; the stages make the calls (docs/reactor.md, "The chat stage") ----
#[test]
fn a_say_answer_that_writes_a_stage_call_as_markup_is_not_posted_and_the_next_question_says_what_to_give() {
    let h = chat_reactor();
    answer(&h, json!([]));
    assert_eq!(sname(&h), json!("chat"));
    let before = replies(&h).len();
    answer(&h, json!("I'll run it now. <edit> os::Process:u1.argv = [\"uname\"] </edit>"));
    assert_eq!(replies(&h).len(), before, "nothing was posted to the person");
    let q = user(&h, open_of(&h).as_str().unwrap());
    assert!(q.contains("a stage call") && q.contains("<edit>"), "{q}");
}
#[test]
fn the_say_question_gives_no_recipe_for_running_programs_and_says_what_say_has() {
    let h = chat_reactor();
    answer(&h, json!([]));
    assert_eq!(sname(&h), json!("chat"));
    let q = user(&h, open_of(&h).as_str().unwrap());
    assert!(!q.contains("argv") && !q.contains("members"), "the how-to of acting is the acting stages' only: {q}");
    assert!(q.contains("in sentences") && q.contains("make the calls"), "{q}");
}

// ---- one write per property in a round: the answer that rests and the ask of the next round do not write `sti` twice (docs/reactor.md, "One write per round") ----
#[test]
fn a_message_that_arrives_with_the_answer_that_rests_starts_the_next_round_and_nothing_is_refused() {
    let h = host();
    continuous(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"members": []})), "person");
    to_edit_c(&h);
    for i in 4..=5 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    // the rest answer and the person's message land in the same step
    let mut reply = Map::new();
    reply.insert("state".into(), json!("done")); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!("stop"));
    h.feed_val("claude::Reply:Reactor-1-6", LinkVal::Props(reply), 1.0);
    h.feed_val("claude::Chunk:Reactor-1-6:0", LinkVal::Props(props(json!({"text": json!([["nothing to do", "true"]]).to_string()}))), 1.0);
    h.write("Reactor:1", "unanswered", json!([{"eid": "m1", "text": "hi"}]), "person");
    h.pump();
    assert_eq!(mist(&h), "", "nothing is refused");
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-7"), "the message asks the next round");
}

/// the properties a setter of the pack writes on `this` (one per line, `this.<prop> = `)
fn pack_writes(setter: &str) -> std::collections::BTreeSet<String> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let text = std::fs::read_to_string(root.join("membrane/packs/reactor.c1f")).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let at = lines.iter().position(|l| l.contains(&format!("on-setter {setter}:"))).unwrap_or_else(|| panic!("no setter {setter}"));
    lines[at + 1..].iter().take_while(|l| l.is_empty() || l.starts_with(' '))
        .filter_map(|l| l.trim_start().strip_prefix("this.").and_then(|r| r.split_once(" = ")).map(|(p, _)| p.to_string())).collect()
}
#[test]
fn no_two_setters_of_the_ask_and_answer_path_write_the_same_property_of_the_reactor() {
    // the engine allows one write per property in a round, and a refused write ends the whole step: each property of the reactor has ONE writer among these
    let setters = ["reactor-stage-ask", "reactor-stage-got", "reactor-lost-requests", "reactor-learn-err", "reactor-account-note", "reactor-worker-gone"];
    let w: Vec<_> = setters.iter().map(|n| (n, pack_writes(n))).collect();
    let mut shared = vec![];
    for (i, (a, wa)) in w.iter().enumerate() { for (b, wb) in &w[i + 1..] {
        let both: Vec<_> = wa.intersection(wb).cloned().collect();
        if !both.is_empty() { shared.push(format!("{a} and {b}: {both:?}")); }
    } }
    // `report` is the one property the answer of `chat` and an account note both write: the note is only written when no question can be asked (flagged in docs/reactor.md, "One write per property")
    shared.retain(|l| !(l.contains("reactor-stage-got and reactor-account-note") && l.contains("[\"report\"]")));
    assert!(shared.is_empty(), "{shared:#?}");
}
#[test]
fn a_chat_round_through_every_stage_leaves_no_refused_write() {
    let h = chat_reactor();
    for _ in 0..12 {
        if open_of(&h).is_null() { break; }
        answer(&h, json!([]));
        assert_eq!(h.get("membrane::Chat:main", "refused"), J::Null, "after {}", sname(&h));
    }
}

// ---- the start of the seat and the first ask share no write; a refused step asks again (docs/reactor.md, "One write per property in a round") ----
#[test]
fn a_seat_that_starts_with_a_person_waiting_asks_at_once_and_nothing_is_refused() {
    let h = chat_reactor();
    let before = h.get("membrane::Chat:main", "n").as_i64().unwrap();
    cliffvm::host::boot_started(&h, &Map::new(), true);
    h.pump();
    assert_eq!(h.get("membrane::Chat:main", "refused"), J::Null, "no write was refused");
    assert!(h.get("membrane::Chat:main", "n").as_i64().unwrap() > before, "the question of the lost turn is asked again");
    assert!(!open_of(&h).is_null());
}
#[test]
fn the_note_of_a_refused_step_is_cleared_by_the_ask_that_follows_it() {
    let h = host();
    continuous(&h);
    h.born("membrane::Chat:main", "Thing", props(json!({"members": []})), "person");
    to_edit_c(&h);
    for i in 4..=5 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-6", json!([["nothing to do", "true"]]));
    assert_eq!(h.get("Reactor:1", "open"), J::Null);
    // a step was refused (the engine's note) and what the reactor is shown changed: the ask is made and takes the note away
    h.write("Reactor:1", "refused", json!("loop: (Reactor:1, sent) already written this round by the field; refused x by reactor-stage-ask."), "person");
    h.write("Reactor:1", "unanswered", json!([{"eid": "m1", "text": "hi"}]), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-7"));
    assert!(h.get("Reactor:1", "refused").is_null(), "{}", h.get("Reactor:1", "refused"));
}

// ---- the live stall of 2026-12-25 09:08: a stored lookup list with an answered entry and one whose child and report are gone ----
#[test]
fn at_the_start_a_lost_lookup_is_dropped_though_an_answered_one_is_kept_beside_it() {
    let h = host();
    staged(&h);
    h.born("ForkReport:think-a-0", "ForkReport", props(json!({"text": "an answer"})), "person");
    h.write("Reactor:1", "sforks", json!([
        {"k": "Reactor:think-a-0", "r": "ForkReport:think-a-0", "j": "q0", "m": "claude", "t": ""},
        {"k": "Reactor:think-a-1", "r": "ForkReport:think-a-1", "j": "q1", "m": "claude", "t": ""}]), "person");
    h.pump();
    cliffvm::host::boot_started(&h, &Map::new(), true);
    h.pump();
    let ks: Vec<String> = h.get("Reactor:1", "sforks").as_array().unwrap().iter().map(|e| e["k"].as_str().unwrap().to_string()).collect();
    assert_eq!(ks, vec!["Reactor:think-a-0".to_string()], "{ks:?}");
}

// ---- the chat says once that its model is not linked while a person waits (docs/reactor.md, "The model is not linked") ----
fn down_notes(h: &Host) -> Vec<String> {
    h.get("membrane::Chat:main", "members").as_array().cloned().unwrap_or_default().iter()
        .filter(|m| h.get(m.as_str().unwrap(), "text").as_str().unwrap_or("").contains("cannot reach my model")).map(|m| m.as_str().unwrap().to_string()).collect()
}
#[test]
fn a_person_waits_and_the_model_peer_is_not_linked_one_note_says_so_once_per_outage() {
    let h = host();
    chat(&h);
    h.born("Peer:claude", "Peer", props(json!({"staged": true, "entry": {"name": "claude", "ns": "claude"}})), "person");
    h.born("Vm:claude", "Vm", props(json!({"kind": "peer", "link": "gone"})), "person");
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main", "server": "claude", "continuous": true, "parents": ["cls:error", "cls:Chat", "cls:reactor", ""]})), "person");
    h.pump();
    assert!(down_notes(&h).is_empty(), "nobody waits: nothing is said");
    person_waits(&h);
    h.write("membrane::Chat:main", "unanswered", json!([{"eid": "membrane::Chat:main:message:000-w", "text": "hello?"}]), "person");
    h.pump();
    assert_eq!(down_notes(&h).len(), 1, "one note");
    h.pump();
    assert_eq!(down_notes(&h).len(), 1, "once");
    assert_eq!(h.get(&down_notes(&h)[0], "via"), json!("account"));
    h.write("Vm:claude", "link", json!("up"), "person");
    h.pump();
    h.write("Vm:claude", "link", json!("gone"), "person");
    h.pump();
    assert_eq!(down_notes(&h).len(), 2, "a second outage is told again");
}

#[test]
fn the_start_sweep_retires_the_roots_of_the_last_run_and_never_one_born_after_the_start() {
    let h = host();
    h.born("Vm:late", "Vm", props(json!({"link": "up"})), "person");   // this run's: a peer that said hello
    for _ in 0..5 { h.pump(); }
    // the sweep reads the store when `started` is set; a read that answers late sees the row of this run's root, which a sweep of the last run's must not take
    let st = h.get("Boot:seat", "started").as_f64().unwrap();
    h.write("Boot:seat", "started", json!(st - 0.001), "person");
    for _ in 0..5 { h.pump(); }
    let old = h.get("Boot:seat", "old_vms");
    assert!(!old.to_string().contains("Vm:late"), "a root written since the start is not swept: {old}");
    assert!(h.exists("Vm:late"), "it is still there");
}

// ---- nothing is left of a finished lookup (docs/reactor.md, "No leftovers") ----
#[test]
fn the_report_of_a_lookup_the_stage_answer_has_taken_is_retired_with_it() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "what is n?", "edit"]]));
    let kid = "Reactor:think-Reactor-1-1-0";
    let rid = h.get(kid, "open").as_str().unwrap().to_string();
    say(&h, &rid, json!("n is one"));
    assert!(h.exists("ForkReport:think-Reactor-1-1-0"), "the report is there until the stage that shows it answers");
    let o = h.get("Reactor:1", "open");
    say(&h, o.as_str().unwrap(), json!([]));
    assert!(!h.exists("ForkReport:think-Reactor-1-1-0"), "the answer took it: the report is gone");
}

#[test]
fn a_say_answer_that_is_only_the_name_of_a_stage_is_not_posted_and_the_next_question_asks_for_words() {
    let h = chat_reactor();
    answer(&h, json!([]));
    assert_eq!(sname(&h), json!("chat"));
    let before = replies(&h).len();
    answer(&h, json!("examine"));
    assert_eq!(replies(&h).len(), before, "the bare stage name was not posted");
    let q = user(&h, open_of(&h).as_str().unwrap());
    assert!(q.contains("a stage call") && q.contains("examine"), "{q}");
}

#[test]
fn a_say_answer_that_prints_the_stage_labels_on_lines_of_their_own_is_not_posted() {
    let h = chat_reactor();
    answer(&h, json!([]));
    assert_eq!(sname(&h), json!("chat"));
    let before = replies(&h).len();
    answer(&h, json!("examine\n\nI need to read the actual current state of the memory entries.\n\nedit\n\nI should write a response that acknowledges what I found.\n\nsay\n\nI looked: nothing is there yet."));
    assert_eq!(replies(&h).len(), before, "a trace of the stages is not an answer to the person");
    let q = user(&h, open_of(&h).as_str().unwrap());
    assert!(q.contains("a stage call") && q.contains("examine"), "the refusal names the stage it found: {q}");
}
#[test]
fn a_say_answer_that_only_mentions_a_stage_in_a_sentence_is_posted() {
    let h = chat_reactor();
    answer(&h, json!([]));
    let before = replies(&h).len();
    answer(&h, json!("I will examine the memory first and then tell you what I find."));
    assert_eq!(replies(&h).len(), before + 1, "words that contain a stage name are words");
}

// ---- a page of the help is read through its getter: the entity names its getters, `entity.getter` reads one (docs/reactor.md, "Examine") ----
fn page_host() -> Host {
    let h = host();
    h.load_pack("pagex", "PACK pagex 1\nLeaf.file on-write x:\n  ALWAYS:\n    this.file = this.file\nLeaf.text getter: 'the words of ' + str(this.file)\n").unwrap();
    h.rebuild();
    staged(&h);
    h.born("Leaf:one", "Leaf", props(json!({"file": "one.md"})), "person");
    h.pump();
    h
}
#[test]
fn an_entity_with_no_question_names_its_getters_and_reads_one_as_entity_dot_getter() {
    let h = page_host();
    say(&h, "Reactor-1-1", json!([["Leaf:one", "", "edit"], ["Leaf:one.text", "", "edit"]]));
    let q = user(&h, "Reactor-1-2");
    assert!(q.contains("getters") && q.contains("Leaf:one.<name>") && q.contains("text"), "{q}");
    assert!(q.contains("the words of one.md"), "the getter's value is read: {q}");
}

// ---- a worker whose request does not fit its model ends with a note (docs/reactor.md, "The question fits the model") ----
fn worker_over(staged_peer: bool) -> Host {
    let h = host();
    h.born("Peer:claude", "Peer", props(json!({"staged": staged_peer, "context": 10})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:w", "Reactor", props(json!({"server": "claude", "returns": "text", "report_to": "ForkReport:w", "stack": [{"t": "Thing:a", "c": "do it", "x": "", "u": "", "k": "fork"}]})), "person");
    h.pump();
    h.pump();
    h
}
fn assert_worker_ended_with_the_note(h: &Host) {
    assert!(h.get("Reactor:w", "open").is_null(), "nothing is sent: {}", h.get("Reactor:w", "open"));
    let t = h.get("ForkReport:w", "text");
    let t = t.as_str().unwrap_or("");
    assert!(t.contains("that model reads 10 tokens at most") && t.contains("name a model with a larger context"), "the note: {t}");
    assert!(!h.exists("Reactor:w"), "the worker ends");
}
#[test]
fn a_staged_worker_whose_question_does_not_fit_its_model_ends_with_a_note_and_sends_nothing() { assert_worker_ended_with_the_note(&worker_over(true)); }
#[test]
fn a_worker_of_the_eight_tool_loop_whose_request_does_not_fit_its_model_ends_with_a_note_and_sends_nothing() { assert_worker_ended_with_the_note(&worker_over(false)); }

// ---- a request that cannot be served comes back as one line (docs/reactor.md, "A request that cannot be served comes back") ----
/// two model peers: `claude` (up, reads 8192 tokens) and `haiku` (a peer the seat runs, linked as `link`)
fn two_peers(link: &str) -> Host {
    let h = host();
    h.born("Peer:claude", "Peer", props(json!({"staged": true, "context": 8192})), "person");
    h.born("Peer:haiku", "Peer", props(json!({"staged": true, "context": 200000, "entry": {"name": "haiku", "ns": "haiku"}})), "person");
    h.born("Vm:haiku", "Vm", props(json!({"link": link})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.pump();
    h
}
fn haiku_worker(h: &Host) {
    h.born("Reactor:2", "Reactor", props(json!({"server": "haiku", "returns": "text", "report_to": "ForkReport:w", "stack": [{"t": "Thing:a", "c": "do it", "x": "", "u": "", "k": "fork"}]})), "person");
    h.pump();
}
fn assert_bounced(h: &Host, why: &str) {
    let t = h.get("ForkReport:w", "text");
    let t = t.as_str().unwrap_or("");
    assert!(t.contains("haiku") && t.contains(why), "the line names the peer and why: {t:?}");
    assert!(t.contains("claude") && t.contains("8192"), "the line names the peer that is up and what it reads: {t:?}");
    assert!(!t.contains("200000"), "the failed peer is not offered again: {t:?}");
    assert!(!h.exists("Reactor:2"), "the worker ends");
    assert!(h.exists("Bounce:haiku"), "the peer is marked as tried");
}
#[test]
fn a_worker_whose_peer_is_not_linked_ends_with_one_line_naming_the_peers_that_are_up() {
    let h = two_peers("gone");
    haiku_worker(&h);
    assert!(h.get("Reactor:2", "open").is_null(), "nothing is asked of a peer that is not there");
    assert_bounced(&h, "not linked");
}
#[test]
fn a_worker_whose_request_the_peer_answers_with_an_error_ends_with_one_line_and_does_not_ask_again() {
    let h = two_peers("up");
    haiku_worker(&h);
    assert_eq!(h.get("Reactor:2", "open"), json!("Reactor-2-1"));
    fail_ns(&h, "haiku", "Reactor-2-1", "you have hit your limit");
    assert_bounced(&h, "hit your limit");
}
#[test]
fn a_worker_started_on_a_peer_that_was_tried_in_the_round_asks_nothing_and_ends_with_the_line() {
    let h = two_peers("up");
    h.born("Bounce:haiku", "Bounce", props(json!({"why": "you have hit your limit"})), "person");
    h.pump();
    haiku_worker(&h);
    assert!(h.get("Reactor:2", "open").is_null(), "the peer is not asked again in the round");
    let t = h.get("ForkReport:w", "text");
    assert!(t.as_str().unwrap_or("").contains("haiku") && t.as_str().unwrap_or("").contains("claude"), "{t}");
    assert!(!h.exists("Reactor:2"));
}
#[test]
fn the_tried_peers_are_forgotten_when_the_chats_round_ends() {
    let h = host();
    staged(&h);
    h.born("Bounce:haiku", "Bounce", props(json!({"why": "x"})), "person");
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([]));
    say(&h, "Reactor-1-5", json!([]));
    say(&h, "Reactor-1-6", json!([["nothing to do", "true"]]));
    assert!(!h.exists("Bounce:haiku"), "a new request may try every peer again");
}

// ---- one size check for every request to a model peer (llm_peer.c1f, docs/reactor.md "The question fits the model") ----
#[test]
fn a_request_over_the_context_of_its_peer_is_answered_with_the_note_whoever_wrote_it() {
    let h = host();
    h.born("Peer:small", "Peer", props(json!({"context": 10})), "person");
    h.born("membrane::LlmMsg:g-1:0", "LlmMsg", props(json!({"role": "user", "content": "x".repeat(400)})), "person");
    h.born("membrane::LlmRequest:g-1", "LlmRequest", props(json!({"server": "small", "messages": ["membrane::LlmMsg:g-1:0"], "tools": []})), "person");
    h.pump();
    let a = h.get("membrane::LlmRequest:g-1", "answer");
    assert_eq!(a["state"], json!("error"), "{a}");
    let e = a["error"].as_str().unwrap_or("");
    assert!(e.contains("that model reads 10 tokens at most; this request is 100") && e.contains("name a model with a larger context"), "{e}");
}
#[test]
fn every_writer_of_a_model_request_is_one_whose_answer_goes_through_the_one_size_check() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../membrane/packs");
    let mut writers: Vec<String> = vec![];
    for e in std::fs::read_dir(&root).unwrap() {
        let p = e.unwrap().path();
        if p.extension().map(|x| x == "c1f").unwrap_or(false) {
            let t = std::fs::read_to_string(&p).unwrap();
            let n = t.matches("= LlmRequest(").count();
            if n > 0 {
                let name = p.file_stem().unwrap().to_string_lossy().to_string();
                assert!(name == "llm_peer" || t.contains("IMPORT llm_peer 1"), "{name} writes a request without the pack that checks its size");
                if name != "llm_peer" {
                    assert!(t.contains("LlmRequest:") && t.contains(").retire = True"), "{name} writes a request and never retires its cells: a cell nobody retires is a slot of the peer's bridge for ever");
                    assert!(t.contains("['up'] != False"), "{name} writes a request to a peer without asking `Peer.up`: a peer that is gone never takes it and never acks it");
                }
                writers.push(format!("{name}:{n}"));
            }
        }
    }
    writers.sort();
    assert_eq!(writers, vec!["grammar:1", "reactor:2", "voice_presence:1"], "a new writer of a model request: it goes through llm_peer's `answer`, and a worker or an ask that must send nothing reads `Peer.limit` first; add it here");
}

// ---- one writer of `fails` (the engine allows one write of a property per round: a second writer in the same round was refused as `loop: ... already written this round`) ----
#[test]
fn the_count_of_failed_answers_has_one_writer_the_answer_taking_setter() {
    let t = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../membrane/packs/reactor.c1f")).unwrap();
    let writers: Vec<&str> = t.lines().filter(|l| l.trim_start().starts_with("this.fails =")).collect();
    assert_eq!(writers.len(), 1, "a second writer of `fails` collides with the first in a round: {writers:?}");
}

// ---- an id argument is an entity id (docs/reactor.md, "An id is an id"): one line, no whitespace, `[ns::]Class:segment...`, class upper-case ----
fn blob() -> String { format!("{} {}", "Read the whole of Chat:main and its members", "x".repeat(5000)) }
fn one_line_refusal(h: &Host, arg: &str) {
    let m = mist(h);
    assert!(m.contains(&format!("{arg} is not an entity id (got Read the whole of Chat:main and its memb")), "{m}");
    assert!(m.len() < 400, "one short line, not the blob: {}", m.len());
}
#[test]
fn an_examine_target_that_is_a_blob_of_text_is_refused_in_one_line_and_not_asked_again_with_it() {
    let h = host(); staged(&h);
    say(&h, "Reactor-1-1", json!([[blob(), "", "edit"]]));
    one_line_refusal(&h, "the thing to examine");
    assert_eq!(h.get("Reactor:1", "sname"), json!("think"), "a refused answer is not asked again at once");
    assert!(user(&h, "Reactor-1-2").len() < 30000, "the next question does not carry the blob");
    assert!(!user(&h, "Reactor-1-2").contains(&"x".repeat(200)), "the blob is not in the next question");
}
#[test]
fn an_examine_of_a_property_or_a_getter_of_a_well_formed_id_still_passes() {
    let h = host(); staged(&h);
    h.born("fs::File:a-b.log:c", "File", props(json!({"n": 1})), "person");
    say(&h, "Reactor-1-1", json!([["Thing:a", "", "edit"], ["Thing:a.n", "", "edit"], ["Unknown:never", "", "edit"]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("edit"), "{}", mist(&h));
}
#[test]
fn a_fork_target_that_is_a_blob_of_text_is_refused_in_one_line() {
    let h = host(); staged(&h);
    to_edit_c(&h);
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5", ""]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("fork"));
    say(&h, "Reactor-1-5", json!([["look at it", "", blob(), ""]]));
    one_line_refusal(&h, "the entity of the fork");
}

// ---- a worker that names `chat` ends; an account nobody waits for starts no round (docs/reactor.md, "The chat stage") ----
/// the 12-26 case: one fork ran 463 rounds and 85 of them were refused for naming `chat`; the refusal is its result and it ends
#[test]
fn a_fork_that_names_chat_ends_with_the_refusal_as_its_result() {
    let h = host();
    staged(&h);
    h.born("Reactor:w", "Reactor", props(json!({"server": "claude", "returns": "text", "report_to": "ForkReport:w", "stack": [{"t": "Thing:a", "c": "", "x": "", "u": "", "k": "fork"}]})), "person");
    h.pump();
    let o = h.get("Reactor:w", "open");
    say(&h, o.as_str().unwrap(), json!([["Thing:a", "", "chat"]]));
    let t = h.get("ForkReport:w", "text");
    let t = t.as_str().unwrap_or("");
    assert!(t.starts_with("failed:") && t.contains("never names `chat`"), "the refusal is the result its caller reads: {t:?}");
    assert!(!h.exists("Reactor:w"), "the fork is over");
    assert_eq!(h.get("Reactor:w", "open"), J::Null, "and is not asked again");
}

/// the words a `chat` stage says while nobody waits are an account: they move nothing the model is shown, so no round starts for them
#[test]
fn an_account_nobody_waits_for_is_not_a_change_the_next_question_shows() {
    let h = chat_reactor();
    nobody_waits(&h);
    answer(&h, json!([["Thing:a", "", "chat"]]));
    assert_eq!(sname(&h), json!("chat"), "the model routed it to chat");
    answer(&h, json!("n is one"));
    assert_eq!(replies(&h).len(), 1, "the account is posted");
    let r = replies(&h)[0].clone();
    assert_eq!(h.get(&r, "via"), json!("account"));
    for _ in 0..6 { if sname(&h) == json!("advance") { break; } answer(&h, json!([])); }
    assert_eq!(sname(&h), json!("advance"));
    answer(&h, json!([["nothing more", "true"]]));
    h.pump();
    let q = user(&h, open_of(&h).as_str().unwrap());
    assert!(q.contains("Nothing changed since your last turn."), "the account is not a change: {q}");
    assert!(!q.contains("n is one"), "and it is not shown to the model as a turn: {q}");
    assert!(!h.get("membrane::Chat:main", "smoved").to_string().contains("n is one"), "an account is not part of what moved");
}

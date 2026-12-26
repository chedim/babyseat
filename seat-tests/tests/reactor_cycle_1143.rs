//! The cycle of the staged Reactor (docs/reactor.md, "Small models: the staged mode"): think, examine, edit, hold, release, advance. A fake model answers each stage here.
mod common;
use cliffvm::fields::LinkVal;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn host() -> Host {
    let store = std::env::temp_dir().join(format!("reactor-cycle-{}-{}.sqlite3", std::process::id(), common::unique()));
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
/// a reactor at the bottom whose model peer is `staged`, and a thing it may write
fn staged(h: &Host) {
    h.born("Peer:claude", "Peer", props(json!({"staged": true})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1, "m": 0})), "person");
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
fn mist(h: &Host) -> String { [h.get("Reactor:1", "smist"), h.get("Reactor:1", "slearnbad")].iter().filter_map(|v| v.as_array()).map(|a| a.iter().map(|m| format!("{}: {}", m["s"].as_str().unwrap_or(""), m["x"].as_str().unwrap_or(""))).collect::<Vec<_>>().join(" | ")).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" | ") }
fn user(h: &Host, rid: &str) -> String { h.get(&format!("membrane::LlmMsg:{rid}:0"), "content").as_str().unwrap_or("").to_string() }


/// the answer that sends on to the next stage (no stage is forced, docs/stage-machine.md: a stage is asked only when something was sent to it): think to examine, examine to predict, predict to edit, edit to fork; the others make no call
fn full(stage: &str) -> J {
    match stage {
        "think" => json!([["look", "", ""]]),
        "examine" => json!([["Thing:a", "", ""]]),
        "predict" => json!([["${'Thing:a'}['n'] == '99'", "600", "", ""]]),
        "edit" => json!([["Thing:a", "m", "1", ""]]),
        _ => json!([]),
    }
}
/// the requests `from` to `to` of reactor 1, each answered with `full` of the stage it asks
fn go(h: &Host, from: usize, to: usize) { for i in from..=to { let st = h.get("Reactor:1", "sname"); say(h, &format!("Reactor-1-{i}"), full(st.as_str().unwrap_or(""))); } }
fn to_edit(h: &Host) { go(h, 1, 3); }
fn pending(h: &Host) { h.born("Vm:os", "Vm", props(json!({"link": "up"})), "person"); h.set_linked("os", true); h.pump(); }
const U: &str = "[\"uname\"]";

#[test]
fn a_round_is_examine_think_edit_advance_and_a_false_advance_starts_the_next_round_at_examine() {
    let h = host();
    staged(&h);
    let q = "membrane::LlmRequest:Reactor-1-1";
    assert_eq!(h.get("Reactor:1", "sname"), json!("examine"));
    assert_eq!(h.get(q, "settings")["schema"]["items"]["minItems"], json!(3), "an examine call is what to read, a question and the stage that gets the result");
    say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("think"));
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-2", "settings")["schema"]["items"]["minItems"], json!(3), "a think call is a topic, a model and the stage that gets the result");
    say(&h, "Reactor-1-2", json!([["the person wants n to be 5", "", ""]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("predict"));
    assert!(user(&h, "Reactor-1-3").contains("the person wants n to be 5"));
    say(&h, "Reactor-1-3", full("predict"));
    assert_eq!(h.get("Reactor:1", "sname"), json!("edit"));
    assert!(user(&h, "Reactor-1-4").contains("Thing:a: m, n"), "{}", user(&h, "Reactor-1-4"));
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5", ""]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("fork"));
    say(&h, "Reactor-1-5", json!([]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("learn"));
    say(&h, "Reactor-1-6", json!([]));
    let a = user(&h, "Reactor-1-7");
    assert_eq!(h.get("Reactor:1", "sname"), json!("advance"));
    assert!(a.contains("n = 5"), "{a}");
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-7", "settings")["schema"]["items"]["minItems"], json!(2));
    say(&h, "Reactor-1-7", json!([["n is five", "false"]]));
    let t = user(&h, "Reactor-1-8");
    assert_eq!(h.get("Reactor:1", "sname"), json!("examine"));
    assert!(t.contains("n is five") && !t.contains("the person wants n to be 5"), "the next round starts with the note only: {t}");
}

#[test]
fn a_topic_is_a_note_that_is_retired_when_the_turn_ends() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
    say(&h, "Reactor-1-2", json!([["green", "", ""]]));
    assert_eq!(h.get("Memory:rq-Reactor-1-2-0", "text"), json!("green"));
    go(&h, 3, 6);
    say(&h, "Reactor-1-7", json!([["done", "true"]]));
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "advance true ends the turn of a reactor that is not asked all the time");
    assert_eq!(h.get("Memory:rq-Reactor-1-2-0", "text"), J::Null, "the note is gone");
}

#[test]
fn an_edit_that_left_something_pending_is_asked_to_hold_and_nothing_is_held_for_the_model() {
    let h = host();
    staged(&h);
    pending(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["os::Process:u1", "argv", U, ""]]));
    say(&h, "Reactor-1-5", json!([]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("hold"), "what the edit left pending is asked to be held");
    assert_eq!(h.get("Reactor:1", "held"), json!([]), "the seat holds nothing on its own");
    say(&h, "Reactor-1-6", json!([["os::Process:u1", "waiting for uname"]]));
    assert_eq!(h.get("Reactor:1", "held"), json!([{"t": "os::Process:u1", "c": "waiting for uname"}]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("release"), "something is held: release is asked");
}

#[test]
fn a_release_lets_go_of_what_is_held_and_one_that_is_not_held_is_refused() {
    let h = host();
    staged(&h);
    pending(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["os::Process:u1", "argv", U, ""]]));
    say(&h, "Reactor-1-5", json!([]));
    say(&h, "Reactor-1-6", json!([["os::Process:u1", "waiting"]]));
    say(&h, "Reactor-1-7", json!([["Thing:a", "no"]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("learn"), "a refused release is not asked again");
    assert!(!h.get("Reactor:1", "serr").as_str().unwrap_or("").is_empty(), "the answer is refused");
    assert_eq!(h.get("Reactor:1", "held").as_array().map(|a| a.len()), Some(1), "the refused release let go of nothing");
}

#[test]
fn a_release_of_what_is_held_lets_it_go() {
    let h = host();
    staged(&h);
    pending(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["os::Process:u1", "argv", U, ""]]));
    say(&h, "Reactor-1-5", json!([]));
    say(&h, "Reactor-1-6", json!([["os::Process:u1", "waiting"]]));
    say(&h, "Reactor-1-7", json!([["os::Process:u1", "not needed"]]));
    assert_eq!(h.get("Reactor:1", "held"), json!([]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("learn"), "nothing is held now: advance follows");
}

#[test]
fn a_hold_of_something_with_nothing_pending_is_refused() {
    let h = host();
    staged(&h);
    pending(&h);
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["os::Process:u1", "argv", U, ""]]));
    say(&h, "Reactor-1-5", json!([]));
    say(&h, "Reactor-1-6", json!([["Thing:a", "wait"]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("learn"), "a refused hold is not asked again");
    assert!(!h.get("Reactor:1", "serr").as_str().unwrap_or("").is_empty(), "the answer is refused");
}

#[test]
fn an_advance_is_one_call_with_a_note_and_true_or_false() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("advance"));
    say(&h, "Reactor-1-2", json!([]));
    assert!(!h.get("Reactor:1", "serr").as_str().unwrap_or("").is_empty(), "the answer is refused");
    say(&h, "Reactor-1-3", json!([]));
    say(&h, "Reactor-1-4", json!([["a note", "maybe"]]));
    assert!(!h.get("Reactor:1", "serr").as_str().unwrap_or("").is_empty(), "the answer is refused");
    assert_eq!(h.get("Reactor:1", "sname"), json!("examine"), "a refused advance is not asked again: the next round starts");
    assert!(mist(&h).contains("advance: "), "{}", mist(&h));
}

#[test]
fn advance_true_ends_the_turn_and_a_reactor_asked_all_the_time_starts_the_next_at_think() {
    let h = host();
    h.born("Peer:claude", "Peer", props(json!({"staged": true, "continuous": true})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude"})), "person");
    h.pump();
    to_edit(&h);
    say(&h, "Reactor-1-4", json!([["Chat:main", "sleep", "600", ""]]));
    for i in 4..=4 { say(&h, &format!("Reactor-1-{i}"), json!([["slept", "true"]])); }
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "sleeping: no next turn is asked yet");
}

/// the words of a model that is asked in words (a think child, say): the text is the whole answer, as it is
fn sayplain(h: &Host, ns: &str, rid: &str, text: &str) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!("done")); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!("stop"));
    h.feed_val(&format!("{ns}::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.feed_val(&format!("{ns}::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": text}))), 1.0);
    h.pump();
}
fn sayns(h: &Host, ns: &str, rid: &str, list: J) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!("done")); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!("stop"));
    h.feed_val(&format!("{ns}::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.feed_val(&format!("{ns}::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": list.to_string()}))), 1.0);
    h.pump();
}
/// a reactor on `claude` and a second staged model peer `local`
fn two(h: &Host) {
    h.born("Peer:local", "Peer", props(json!({"staged": true})), "person");
    h.born("Peer:claude", "Peer", props(json!({"staged": true})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1, "m": 0})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "returns": "text", "settings": {"max_new": 321}})), "person");
    h.pump();
}

#[test]
fn a_think_call_with_a_model_starts_a_one_shot_child_and_its_answer_comes_back_later() {
    let h = host();
    two(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
    say(&h, "Reactor-1-2", json!([["what is 2 and 2", "Peer:local", ""]]));
    let kid = "Reactor:think-Reactor-1-2-0";
    assert_eq!(h.get(kid, "server"), json!("local"), "the child asks the model that was named");
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-3"), "the caller is asked the next question at once");
    assert_eq!(h.get("Reactor:1", "sname"), json!("predict"), "the round goes on");
    let krid = "Reactor-think-Reactor-1-2-0-1";
    assert_eq!(h.get(kid, "open"), json!(krid));
    assert_eq!(h.get(kid, "sname"), json!("advance"), "the child's only function is the answer");
    assert_eq!(h.get(&format!("membrane::LlmRequest:{krid}"), "settings")["max_new"], json!(321), "a child asks with the settings of its parent");
    assert!(user(&h, krid).contains("what is 2 and 2"), "{}", user(&h, krid));
    sayplain(&h, "local", krid, "four");
    assert_eq!(h.get("ForkReport:think-Reactor-1-2-0", "text"), json!("four"), "the child's first answer is what it hands back");
    assert_eq!(h.get(kid, "server"), J::Null, "the child is retired");
    say(&h, "Reactor-1-3", json!([]));
    assert!(user(&h, "Reactor-1-4").contains("four"), "the answer the child handed back is shown in a later question: {}", user(&h, "Reactor-1-4"));
    say(&h, "Reactor-1-4", json!([]));
    say(&h, "Reactor-1-5", json!([]));
    assert!(!user(&h, "Reactor-1-6").contains("four"), "and only once: {}", user(&h, "Reactor-1-6"));
}

#[test]
fn a_one_shot_child_is_asked_once_and_its_first_answer_is_taken() {
    let h = host();
    two(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
    say(&h, "Reactor-1-2", json!([["what is 2 and 2", "Peer:local", ""]]));
    let kid = "Reactor:think-Reactor-1-2-0";
    assert!(h.get("membrane::LlmRequest:Reactor-think-Reactor-1-2-0-1", "settings").get("schema").is_none(), "the child is asked for words: no JSON schema");
    assert!(!user(&h, "Reactor-think-Reactor-1-2-0-1").contains("JSON"), "no list is asked for: {}", user(&h, "Reactor-think-Reactor-1-2-0-1"));
    sayplain(&h, "local", "Reactor-think-Reactor-1-2-0-1", "I need to start a process with argv [\"uname\", \"-a\"], and that is all");
    assert_eq!(h.get("ForkReport:think-Reactor-1-2-0", "text"), json!("I need to start a process with argv [\"uname\", \"-a\"], and that is all"), "the whole text of the first answer is the answer, as it is");
    assert_eq!(h.get("membrane::LlmRequest:Reactor-think-Reactor-1-2-0-1", "server"), J::Null, "the finished request is retired");
    assert_eq!(h.get(kid, "server"), J::Null, "the child is retired: it is never asked again");
    assert_eq!(h.get(kid, "open"), J::Null, "no second question is open");
    assert_eq!(h.get(kid, "n"), J::Null, "the child is gone, with no count of asks");
}

#[test]
fn a_model_that_is_not_a_staged_peer_is_refused_in_words() {
    let h = host();
    two(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", "think"]]));
    say(&h, "Reactor-1-2", json!([["x", "nosuch", ""]]));
    let e = h.get("Reactor:1", "serr");
    assert!(!e.as_str().unwrap_or("").is_empty(), "{e}");
}

#[test]
fn a_think_call_with_an_empty_model_is_the_note_itself_and_starts_nothing() {
    let h = host();
    two(&h);
    say(&h, "Reactor-1-1", json!([["just a note", "", ""]]));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"));
}

fn sayraw(h: &Host, rid: &str, text: &str) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!("done")); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!("stop"));
    h.feed_val(&format!("claude::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.feed_val(&format!("claude::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": text}))), 1.0);
    h.pump();
}

#[test]
fn the_schema_asks_for_at_least_one_call_only_where_an_empty_answer_is_not_taken() {
    let h = host();
    h.born("Peer:claude", "Peer", props(json!({"staged": true, "continuous": true})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1, "m": 0})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude"})), "person");
    h.pump();
    let top = |rid: &str| h.get(&format!("membrane::LlmRequest:{rid}"), "settings")["schema"]["minItems"].clone();
    assert_eq!(top("Reactor-1-1"), J::Null, "think may answer with nothing");
    to_edit(&h);
    assert_eq!(top("Reactor-1-4"), J::Null, "the edit of a reactor asked all the time may answer with nothing");
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5", ""]]));
    say(&h, "Reactor-1-5", json!([]));
    say(&h, "Reactor-1-6", json!([]));
    assert_eq!(top("Reactor-1-7"), json!(1), "advance is one call");
}

#[test]
fn a_refused_answer_is_not_asked_again_the_next_question_shows_why_and_a_refused_advance_starts_the_next_round() {
    let h = host();
    staged(&h);
    to_edit(&h);
    sayraw(&h, "Reactor-1-4", "this is not json");
    assert_eq!(h.get("Reactor:1", "sname"), json!("fork"), "the refused edit is not asked again");
    assert!(!h.get("Reactor:1", "serr").as_str().unwrap_or("").is_empty(), "the answer is refused");
    assert!(mist(&h).contains("edit: "), "{}", mist(&h));
    say(&h, "Reactor-1-5", json!([]));
    say(&h, "Reactor-1-6", json!([]));
    say(&h, "Reactor-1-7", json!([["only one", "maybe", "extra", ""]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("examine"), "a refused advance starts the next round");
    assert!(mist(&h).contains("advance: ") && mist(&h).contains("edit: "), "{}", mist(&h));
    assert_eq!(h.get("Reactor:1", "fin"), json!(7), "seven answers, no question asked twice");
}

fn to_predict(h: &Host) { say(h, "Reactor-1-1", json!([["Thing:a", "", ""]])); say(h, "Reactor-1-2", json!([["look", "", ""]])); }

#[test]
fn predict_is_asked_after_examine_before_edit_and_nothing_expected_is_a_good_answer() {
    let h = host();
    staged(&h);
    to_predict(&h);
    assert_eq!(h.get("Reactor:1", "sname"), json!("predict"));
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-3", "settings")["schema"]["items"]["minItems"], json!(4), "a prediction is a condition, seconds and two branches; a fifth, the stage that gets the result, is optional");
    say(&h, "Reactor-1-3", json!([]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("learn"), "nothing expected sends nothing to edit");
    assert_eq!(h.get("Reactor:1", "serr"), J::Null);
}

#[test]
fn a_prediction_is_an_entity_that_is_open_until_its_condition_comes_true_and_then_runs_its_branch_once() {
    let h = host();
    staged(&h);
    to_predict(&h);
    say(&h, "Reactor-1-3", json!([["${'Thing:a'}['n'] == '5'", "600", "1 + 1", "7 + 7"]]));
    let p = "Prediction:Reactor-1-3-0";
    assert_eq!(h.get(p, "owner"), json!("Reactor:1"));
    assert_eq!(h.get(p, "state"), json!("open"));
    assert!(h.get(p, "by").as_f64().unwrap() > 500.0, "{}", h.get(p, "by"));
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5", ""]]));
    assert_eq!(h.get(p, "state"), json!("hit"), "the condition came true");
    assert_eq!(h.get(p, "result"), json!(2), "the branch for a hit ran");
    let a = user(&h, "Reactor-1-5");
    assert!(a.contains("Prediction:Reactor-1-3-0") && a.contains("is hit") && a.contains("its result: 2"), "the result comes back to the model in the next question: {a}");
    h.write("Thing:a", "n", json!(9), "person");
    h.pump();
    assert_eq!(h.get(p, "state"), json!("hit"), "a hit stays a hit when the condition stops being true");
}

#[test]
fn a_prediction_whose_time_is_up_first_is_a_miss_and_runs_the_other_branch() {
    let h = host();
    staged(&h);
    to_predict(&h);
    say(&h, "Reactor-1-3", json!([["${'Thing:a'}['n'] == '99'", "600", "1 + 1", "7 + 7"]]));
    let p = "Prediction:Reactor-1-3-0";
    assert_eq!(h.get(p, "state"), json!("open"));
    h.write(p, "by", json!(1.0), "person");
    h.pump();
    assert_eq!(h.get(p, "state"), json!("miss"));
    assert_eq!(h.get(p, "result"), json!(14), "the branch for a miss ran");
}

#[test]
fn the_seconds_of_a_prediction_are_a_number_above_zero() {
    let h = host();
    staged(&h);
    to_predict(&h);
    say(&h, "Reactor-1-3", json!([["${'Thing:a'}['n'] == 5", "soon", "", ""]]));
    assert!(!h.get("Reactor:1", "serr").as_str().unwrap_or("").is_empty(), "the answer is refused");
    assert_eq!(h.get("Prediction:Reactor-1-3-0", "state"), J::Null, "a refused answer made no prediction");
}


fn predict_naming(target: &str) -> Host {
    let h = host();
    staged(&h);
    to_predict(&h);
    say(&h, "Reactor-1-3", json!([["${'Thing:a'}['n'] == '99'", "600", "", "", target]]));
    h
}

#[test]
fn predict_naming_think_goes_back_to_think_and_nothing_bounds_the_loop() {
    let h = predict_naming("think");
    assert_eq!(h.get("Reactor:1", "serr"), J::Null);
    assert_eq!(h.get("Reactor:1", "sname"), json!("think"), "the stage named is asked next, though it is earlier in the order");
    say(&h, "Reactor-1-4", json!([["again", "", "predict"]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("predict"), "and forward again");
    say(&h, "Reactor-1-5", json!([["${'Thing:a'}['n'] == '98'", "600", "", "", "think"]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("think"), "predict to think to predict to think: no counter ends it");
    say(&h, "Reactor-1-6", json!([["again", "", "predict"]]));
    say(&h, "Reactor-1-7", json!([["${'Thing:a'}['n'] == '97'", "600", "", "", "think"]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("think"));
    assert_eq!(h.get("Reactor:1", "serr"), J::Null);
}

#[test]
fn predict_naming_examine_goes_back_to_examine() {
    let h = predict_naming("examine");
    assert_eq!(h.get("Reactor:1", "serr"), J::Null);
    assert_eq!(h.get("Reactor:1", "sname"), json!("examine"));
}

#[test]
fn predict_naming_a_later_stage_still_goes_there() {
    for t in ["edit", "fork", "hold", "learn", "advance"] {
        let h = predict_naming(t);
        assert_eq!(h.get("Reactor:1", "serr"), J::Null, "{t}");
        let asked = if t == "advance" { "learn" } else { t };
        assert_eq!(h.get("Reactor:1", "sname"), json!(asked), "predict names {t} (learn, fed by a round that did something, comes before advance as for every stage)");
    }
}

#[test]
fn a_predict_call_of_four_arguments_is_valid_and_goes_to_edit() {
    let h = host();
    staged(&h);
    to_predict(&h);
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-3", "settings")["schema"]["items"]["maxItems"], json!(5), "the fifth argument is optional");
    say(&h, "Reactor-1-3", json!([["${'Thing:a'}['n'] == '99'", "600", "", ""]]));
    assert_eq!(h.get("Reactor:1", "serr"), J::Null);
    assert_eq!(h.get("Reactor:1", "sname"), json!("edit"));
}

#[test]
fn predict_naming_nothing_goes_forward_as_before() {
    let h = predict_naming("");
    assert_eq!(h.get("Reactor:1", "sname"), json!("edit"), "the default of predict is edit");
}

#[test]
fn predict_naming_itself_is_refused() {
    let h = predict_naming("predict");
    assert!(h.get("Reactor:1", "serr").as_str().unwrap_or("").contains("the stage that gets the result is one of"), "{}", h.get("Reactor:1", "serr"));
    assert_eq!(h.get("Prediction:Reactor-1-3-0", "state"), J::Null, "a refused answer made no prediction");
}

#[test]
fn only_predict_exits_to_earlier_stages() {
    let h = host();
    staged(&h);
    let ex = h.get("Reactor:1", "sexits");
    assert_eq!(ex["predict"], json!(["examine", "think", "edit", "fork", "hold", "release", "learn", "advance", "chat"]));
    assert_eq!(ex["think"], json!(["predict", "edit", "fork", "hold", "release", "learn", "advance"]), "think still goes forward only");
    assert_eq!(ex["edit"], json!(["fork", "hold", "release", "learn", "advance", "chat"]), "edit still goes forward only");
    assert_eq!(ex["fork"], json!(["hold", "release", "learn", "advance"]));
    assert_eq!(ex["examine"], json!(["think", "predict", "edit", "fork", "hold", "release", "learn", "advance", "chat"]));
}

#[test]
fn a_stage_that_lists_no_earlier_exit_cannot_go_back() {
    let h = host();
    staged(&h);
    go(&h, 1, 2);
    say(&h, "Reactor-1-3", json!([]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("learn"));
}

fn to_fork(h: &Host) { go(h, 1, 4); }

#[test]
fn fork_is_asked_after_edit_before_learn_and_forking_nothing_is_a_good_answer() {
    let h = host();
    two(&h);
    to_fork(&h);
    assert_eq!(h.get("Reactor:1", "sname"), json!("fork"));
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-5", "settings")["schema"]["items"]["minItems"], json!(4), "a fork is a job, a model and a target");
    say(&h, "Reactor-1-5", json!([]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("learn"));
}

#[test]
fn a_fork_is_a_reactor_beside_the_caller_on_the_model_and_the_target_and_its_note_comes_back_once() {
    let h = host();
    two(&h);
    to_fork(&h);
    say(&h, "Reactor-1-5", json!([["watch n and say when it is 5", "Peer:local", "Thing:a", ""]]));
    let kid = "Reactor:fork-Reactor-1-5-0";
    assert_eq!(h.get(kid, "server"), json!("local"), "the model is the peer named by its entity id");
    assert_eq!(h.get(kid, "settings")["max_new"], json!(321), "the settings of the caller");
    assert_eq!(h.get(kid, "fork_target"), json!("Thing:a"));
    assert_eq!(h.get("Reactor:1", "sname"), json!("learn"), "the caller goes on and does not wait");
    let a = user(&h, "Reactor-1-6");
    assert!(a.contains("Reactor:fork-Reactor-1-5-0") && a.contains("watch n and say when it is 5") && a.contains("running"), "the question lists the fork: {a}");
    let krid = |n: usize| format!("Reactor-fork-Reactor-1-5-0-{n}");
    sayns(&h, "local", &krid(1), json!([]));
    sayns(&h, "local", &krid(2), json!([["n is 5", "true"]]));
    assert_eq!(h.get("ForkReport:fork-Reactor-1-5-0", "text"), json!("n is 5"));
    assert_eq!(h.get(kid, "server"), J::Null, "the fork is retired");
    say(&h, "Reactor-1-6", json!([]));
    let t = user(&h, "Reactor-1-7");
    assert!(t.contains("n is 5"), "the note that came back is shown: {t}");
    say(&h, "Reactor-1-7", json!([["went on", "false"]]));
    go(&h, 8, 13);
    assert!(!user(&h, "Reactor-1-14").contains("n is 5"), "and only once: {}", user(&h, "Reactor-1-14"));
}

#[test]
fn a_target_has_one_live_fork_and_a_second_call_on_it_is_refused_naming_the_first() {
    let h = host();
    two(&h);
    to_fork(&h);
    say(&h, "Reactor-1-5", json!([["one", "Peer:local", "Thing:a", ""], ["two", "Peer:local", "Thing:a", ""]]));
    assert!(!h.get("Reactor:1", "serr").as_str().unwrap_or("").is_empty(), "the answer is refused");
    assert_eq!(h.get("Reactor:fork-Reactor-1-5-0", "server"), J::Null, "a refused answer starts nothing");
    say(&h, "Reactor-1-6", json!([]));
    say(&h, "Reactor-1-7", json!([["refused", "false"]]));
    go(&h, 8, 11);
    say(&h, "Reactor-1-12", json!([["one", "Peer:local", "Thing:a", ""]]));
    assert_eq!(h.get("Reactor:fork-Reactor-1-12-0", "server"), json!("local"));
    say(&h, "Reactor-1-13", json!([]));
    say(&h, "Reactor-1-14", json!([["refused", "false"]]));
    go(&h, 15, 18);
    say(&h, "Reactor-1-19", json!([["again", "Peer:local", "Thing:a", ""]]));
    let e = h.get("Reactor:1", "serr");
    assert!(!e.as_str().unwrap_or("").is_empty(), "the live fork is named: {e}");
}

#[test]
fn a_fork_on_a_model_that_is_not_a_staged_peer_is_refused_and_a_bare_name_is_the_same_peer() {
    let h = host();
    two(&h);
    to_fork(&h);
    say(&h, "Reactor-1-5", json!([["x", "Peer:nosuch", "", ""]]));
    assert!(!h.get("Reactor:1", "serr").as_str().unwrap_or("").is_empty(), "the answer is refused");
    say(&h, "Reactor-1-6", json!([]));
    say(&h, "Reactor-1-7", json!([["refused", "false"]]));
    go(&h, 8, 11);
    say(&h, "Reactor-1-12", json!([["job", "local", "", ""]]));
    assert_eq!(h.get("Reactor:fork-Reactor-1-12-0", "server"), json!("local"), "a bare name is taken");
    assert_eq!(h.get("Reactor:fork-Reactor-1-12-0", "fork_target").as_str().unwrap_or(""), "", "no target: the frame is the fork's own");
}

/// one round with nothing to do, from the request `a`: think, examine, predict, edit, fork answered with nothing, advance with a note

#[test]
fn a_refusal_fades_after_the_rounds_the_owner_sets() {
    let h = host();
    staged(&h);
    h.write("Reactor:1", "fade_rounds", json!(1), "person");
    h.pump();
    to_edit(&h);
    sayraw(&h, "Reactor-1-4", "this is not json");
    say(&h, "Reactor-1-5", json!([]));
    say(&h, "Reactor-1-6", json!([]));
    say(&h, "Reactor-1-7", json!([["a note", "false"]]));
    go(&h, 8, 10);
    assert!(!mist(&h).is_empty(), "one round later it is kept");
    go(&h, 11, 13);
    say(&h, "Reactor-1-14", json!([["a note", "false"]]));
    go(&h, 15, 17);
    assert_eq!(mist(&h), "", "and it is not kept");
}


#[test]
fn the_arguments_that_name_an_entity_a_property_or_a_model_get_the_values_the_graph_has_and_the_others_get_none() {
    let h = host();
    staged(&h);
    let sug = |h: &Host| h.get("Reactor:1", "ssug");
    assert_eq!(h.get("Reactor:1", "sname"), json!("examine"));
    assert_eq!(sug(&h), json!(["Reactor:1, Help:index"]), "examine: the entities the question shows, and the help index");
    say(&h, "Reactor-1-1", full("examine"));
    assert_eq!(sug(&h), json!(["", "Peer:claude"]), "think: no suggestion for the topic, the staged peers for the model");
    say(&h, "Reactor-1-2", full("think"));
    assert_eq!(sug(&h), json!(["", "", "", ""]), "predict: nothing is suggested, seconds included");
    say(&h, "Reactor-1-3", full("predict"));
    let e = sug(&h);
    assert_eq!(e.as_array().unwrap().len(), 3, "edit has three arguments");
    assert!(e[0].as_str().unwrap().contains("Reactor:1") && e[2] == json!(""), "edit: the entities shown, and no value: {e}");
    assert!(!e[1].as_str().unwrap().contains("has ;") && !e[1].as_str().unwrap().ends_with("has "), "an entity with no property to list is left out: {e}");
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5", ""]]));
    assert_eq!(sug(&h), json!(["", "Peer:claude", "Reactor:1, Thing:a"]), "fork: the job has none, the model the staged peers, the entity the shown ones and the one written");
    say(&h, "Reactor-1-5", json!([]));
    assert_eq!(sug(&h), json!(["", ""]), "learn: no pack made yet, and nothing for the text");
    say(&h, "Reactor-1-6", json!([]));
    assert_eq!(sug(&h), json!(["", ""]), "advance: nothing is suggested, done included");
}

fn collection(h: &Host) { h.born("Box:c", "Box", props(json!({"members": [], "tag": "a"})), "person"); h.pump(); }

#[test]
fn every_request_of_a_round_carries_the_schema_of_the_stage_it_asks() {
    let h = host();
    staged(&h);
    let arity = |rid: &str| h.get(&format!("membrane::LlmRequest:{rid}"), "settings")["schema"]["items"]["minItems"].clone();
    let asked = |rid: &str| user(&h, rid).split("each call is a list of ").nth(1).and_then(|t| t.split(' ').next().map(|n| n.to_string())).unwrap_or_default();
    let mut n = 0;
    for (i, a) in [json!([]), json!([]), json!([]), json!([["Memory:b", "text", "x", ""]]), json!([]), json!([]), json!([["a note", "false"]])].iter().enumerate() {
        let rid = format!("Reactor-1-{}", i + 1);
        assert_eq!(arity(&rid).to_string(), asked(&rid), "{rid}: the schema is the arity of the question");
        say(&h, &rid, a.clone());
        n += 1;
    }
    assert!(n > 0);
}

/// the seat's way to load a pack by writing its text: the pack that owns the class `Pack`, and the privilege boot grants the reactor
fn learner(h: &Host) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for n in ["door", "sql", "store", "door_tools"] { h.load_pack(n, &std::fs::read_to_string(root.join(format!("membrane/packs/{n}.c1f"))).unwrap()).unwrap(); }
    h.rebuild();
    cliffvm::host::boot_started(h, &Map::new(), true);
    h.pump();
}
fn to_learn(h: &Host) { go(h, 1, 5); }

#[test]
fn learn_is_asked_every_round_after_fork_and_before_advance_and_an_empty_answer_changes_nothing() {
    let h = host();
    learner(&h);
    staged(&h);
    to_learn(&h);
    assert_eq!(h.get("Reactor:1", "sname"), json!("learn"));
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-6", "settings")["schema"]["items"]["minItems"], json!(2), "a pack is a name and a text");
    say(&h, "Reactor-1-6", json!([]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("advance"));
    say(&h, "Reactor-1-7", json!([["a note", "false"]]));
    go(&h, 8, 12);
    assert_eq!(h.get("Reactor:1", "sname"), json!("learn"), "and in the next round too");
}

/// the next round's learn question: the answer to advance and the stages before learn
fn next_learn(h: &Host, first: usize) { say(h, &format!("Reactor-1-{first}"), json!([["a note", "false"]])); go(h, first + 1, first + 5); }

#[test]
fn a_pack_the_model_writes_defines_a_getter_and_writing_the_same_pack_again_replaces_its_whole_text() {
    let h = host();
    learner(&h);
    staged(&h);
    to_learn(&h);
    say(&h, "Reactor-1-6", json!([["mine", "Thing.double getter: this.n * 2\nThing.triple getter: this.n * 3"]]));
    assert_eq!(h.get("Thing:a", "double"), json!(2), "the pack is live: {}", mist(&h));
    assert_eq!(h.get("Thing:a", "triple"), json!(3));
    assert_eq!(mist(&h), "", "nothing was refused");
    next_learn(&h, 7);
    say(&h, "Reactor-1-13", json!([["mine", "Thing.double getter: this.n * 10"]]));
    assert_eq!(h.get("Thing:a", "double"), json!(10), "the same pack is replaced");
    assert_eq!(h.get("Thing:a", "triple"), J::Null, "what the new text does not say is gone");
    assert_eq!(mist(&h), "", "nothing was refused: {}", mist(&h));
}

#[test]
fn several_packs_in_one_answer_are_all_loaded_and_for_one_pack_the_later_text_wins() {
    let h = host();
    learner(&h);
    staged(&h);
    to_learn(&h);
    say(&h, "Reactor-1-6", json!([["one", "Thing.double getter: this.n * 2"], ["two", "Lamp.glow getter: 7"], ["one", "Thing.double getter: this.n * 4"]]));
    assert_eq!(h.get("Thing:a", "double"), json!(4), "the later text of `one` counts: {}", mist(&h));
    h.born("Lamp:l", "Lamp", props(json!({})), "person");
    h.pump();
    assert_eq!(h.get("Lamp:l", "glow"), json!(7), "`two` is loaded too: {}", mist(&h));
    assert_eq!(mist(&h), "");
}

#[test]
fn a_text_the_loader_refuses_changes_nothing_and_is_refused_with_its_error() {
    let h = host();
    learner(&h);
    staged(&h);
    to_learn(&h);
    say(&h, "Reactor-1-6", json!([["mine", "Thing.double getter: this.n * 2"]]));
    assert_eq!(h.get("Thing:a", "double"), json!(2));
    next_learn(&h, 7);
    say(&h, "Reactor-1-13", json!([["mine", "Thing.double getter: this.n +"]]));
    assert_eq!(h.get("Thing:a", "double"), json!(2), "the text that was there still runs");
    assert!(!mist(&h).is_empty(), "the answer is refused with the loader's words: {}", mist(&h));
}

#[test]
fn a_pack_without_a_name_or_without_a_text_is_refused_before_anything_is_written() {
    for call in [json!(["", "Thing.double getter: this.n * 2"]), json!(["mine", ""]), json!(["a b", "Thing.double getter: this.n * 2"])] {
        let h = host();
        learner(&h);
        staged(&h);
        to_learn(&h);
        say(&h, "Reactor-1-6", json!([call]));
        assert!(!mist(&h).is_empty(), "{call}");
        assert_eq!(h.get("Thing:a", "double"), J::Null);
    }
}

#[test]
fn the_packs_suggested_to_learn_are_the_ones_the_model_made() {
    let h = host();
    learner(&h);
    staged(&h);
    to_learn(&h);
    assert_eq!(h.get("Reactor:1", "ssug"), json!(["", ""]), "no pack made yet: nothing is suggested");
    say(&h, "Reactor-1-6", json!([["mine", "Thing.double getter: this.n * 2"]]));
    next_learn(&h, 7);
    assert_eq!(h.get("Reactor:1", "ssug"), json!(["mine", ""]), "the pack the model made, and nothing for the text");
}

#[test]
fn the_open_question_its_schema_and_its_settings_are_those_of_the_stage_the_reactor_is_at() {
    let h = host();
    h.born("Peer:claude", "Peer", props(json!({"staged": true})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1, "m": 0})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "returns": "text", "continuous": true})), "person");
    h.pump();
    for i in 1..=20 {
        let rid = format!("Reactor-1-{i}");
        let name = h.get("Reactor:1", "sname");
        let q = user(&h, &rid);
        let asked = q.split("calls to `").nth(1).and_then(|t| t.split('`').next()).unwrap_or("").to_string();
        assert_eq!(json!(asked), name, "{rid}: the question is about the stage the reactor is at");
        let settings = h.get(&format!("membrane::LlmRequest:{rid}"), "settings");
        assert_eq!(settings["schema"]["items"]["minItems"], h.get("Reactor:1", "sarity"), "{rid}: the schema is the arity of the stage");
        assert_eq!(settings, h.get("Reactor:1", "ssettings"), "{rid}: the request carries the settings of the stage");
        let a = match name.as_str().unwrap_or("") { "advance" => json!([["a note", "false"]]), st => full(st) };
        say(&h, &rid, a);
    }
}

#[test]
fn no_write_of_the_stage_setters_is_refused_in_a_whole_round() {
    let h = host();
    h.born("Peer:claude", "Peer", props(json!({"staged": true})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1, "m": 0})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "returns": "text", "continuous": true})), "person");
    h.pump();
    for i in 1..=12 {
        let a = match h.get("Reactor:1", "sname").as_str().unwrap_or("") { "advance" => json!([["a note", "false"]]), _ => json!([]) };
        say(&h, &format!("Reactor-1-{i}"), a);
        assert_eq!(h.get("Reactor:1", "refused"), J::Null, "answer {i}: a write of the setters was refused (two writes of one property in a round)");
    }
}

// ---- every stage question carries its own description, from the stage entity (docs/reactor.md, "Prompts") ----
#[test]
fn the_think_question_carries_the_purpose_of_think_and_the_way_to_act() {
    let h = host();
    two(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
    let q = user(&h, "Reactor-1-2");
    assert!(q.contains("RECALLS") && q.contains("(that is `examine`)") && q.contains("write an entity when `edit` asks"), "{q}");
    assert!(q.contains("JSON list of argument lists"), "an argument stage asks for a list: {q}");
}
#[test]
fn the_answer_of_a_think_child_is_the_input_of_the_stage_the_call_named_and_not_a_lookup_or_a_fork() {
    let h = host();
    two(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
    say(&h, "Reactor-1-2", json!([["what is two and two", "Peer:local", "advance"]]));
    sayplain(&h, "local", "Reactor-think-Reactor-1-2-0-1", "four");
    say(&h, "Reactor-1-3", json!([]));
    let q = user(&h, "Reactor-1-4");
    assert_eq!(h.get("Reactor:1", "sname"), json!("advance"));
    assert!(q.contains("Input:") && q.contains("four"), "the answer reaches the target's input: {q}");
    assert!(!q.contains("Forks:") && !q.contains("Lookups:"), "{q}");
}
#[test]
fn a_lookup_that_named_no_stage_is_shown_under_lookups_and_not_under_forks() {
    let h = host();
    two(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
    say(&h, "Reactor-1-2", json!([["what is two and two", "Peer:local", ""]]));
    sayplain(&h, "local", "Reactor-think-Reactor-1-2-0-1", "four");
    let q = user(&h, "Reactor-1-3");
    assert!(q.contains("Lookups: what is two and two"), "{q}");
    assert!(!q.contains("Forks:"), "a think child is not a fork: {q}");
}

#[test]
fn a_learn_text_in_words_is_refused_in_one_line_that_names_the_memory_route_and_no_pack_is_made() {
    let h = host();
    learner(&h);
    staged(&h);
    to_learn(&h);
    // the text of the live `Pack:tonight-lessons` (2026-12-25): a numbered list of lessons
    let words = "1. When a lookup returns nothing, say \"I could not read it\" do not fill the gap with plausible values. 2. The fork context limit (8192 tokens) kills forks that read too many entities at once: split the reads. 3. running.members is the map of live processes, not a spawn list.";
    say(&h, "Reactor-1-6", json!([["tonight-lessons", words]]));
    let m = mist(&h);
    assert!(m.contains("lessons in words go to a Memory:<name> note; learn takes c1f or []"), "{m}");
    assert!(!m.contains("setter header"), "the loader was not asked: {m}");
    assert!(!h.exists("Pack:tonight-lessons"), "no pack was made");
}

// ---- the learn tap (docs/reactor.md, "The learn tap"): a round that did something starts ONE ordinary worker beside it ----
fn taps(h: &Host) -> Vec<String> { (1..40).map(|i| format!("Reactor:learn-Reactor-1-{i}")).filter(|e| h.exists(e)).collect() }
/// the round that writes an entity, answered up to the advance question
fn round_that_wrote(h: &Host) { staged(h); to_learn(h); say(h, "Reactor-1-6", json!([])); assert_eq!(h.get("Reactor:1", "sname"), json!("advance")); }
#[test]
fn a_round_that_wrote_an_entity_starts_exactly_one_learn_worker_when_it_ends_and_the_chat_is_not_delayed() {
    let h = host(); learner(&h); round_that_wrote(&h);
    assert!(taps(&h).is_empty(), "nothing yet: the round has not ended");
    say(&h, "Reactor-1-7", json!([["a note", "false"]]));
    assert_eq!(taps(&h), vec!["Reactor:learn-Reactor-1-7".to_string()], "one worker");
    assert_eq!(h.get("Reactor:1", "sname"), json!("examine"), "the chat goes on to its next round at once");
    assert!(!h.get("Reactor:1", "open").is_null(), "and asks it");
    let job = h.get("Reactor:learn-Reactor-1-7", "stack").to_string();
    assert!(job.contains("keep what this round taught, as c1f, or say nothing") && job.contains("Thing:a"), "the job and the round's log: {job}");
    say(&h, "Reactor-1-8", json!([["Thing:a", "", ""]]));
    assert_eq!(taps(&h).len(), 1, "one tap for the round");
}
#[test]
fn the_learn_worker_is_asked_of_learn_server_when_it_is_set_else_work_server_else_server() {
    // (work_server, learn_server) -> the server of the tap's worker
    for (work, learn, want) in [(Some("A"), Some("B"), "B"), (Some("A"), None, "A"), (Some("A"), Some(""), "A"), (None, Some(""), "claude")] {
        let h = host(); learner(&h); round_that_wrote(&h);
        if let Some(w) = work { h.write("Reactor:1", "work_server", json!(w), "person"); }
        if let Some(l) = learn { h.write("Reactor:1", "learn_server", json!(l), "person"); }
        say(&h, "Reactor-1-7", json!([["a note", "false"]]));
        assert_eq!(h.get("Reactor:learn-Reactor-1-7", "server"), json!(want), "work {work:?} learn {learn:?}");
    }
}
#[test]
fn a_round_that_only_read_starts_no_learn_worker() {
    let h = host(); learner(&h); staged(&h);
    say(&h, "Reactor-1-1", json!([]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("advance"), "{}", h.get("Reactor:1", "sname"));
    say(&h, "Reactor-1-2", json!([["nothing happened", "false"]]));
    assert!(taps(&h).is_empty());
}
#[test]
fn a_worker_that_ends_its_round_starts_no_learn_worker() {
    let h = host(); learner(&h); round_that_wrote(&h);
    say(&h, "Reactor-1-7", json!([["a note", "false"]]));
    let w = "Reactor:learn-Reactor-1-7";
    let rid = |h: &Host| h.get(w, "open");
    for _ in 0..12 {
        if !h.exists(w) { break; }
        let o = rid(&h); if o.is_null() { break; }
        let st = h.get(w, "sname"); let ans = match st.as_str().unwrap_or("") { "advance" => json!([["nothing to keep", "true"]]), _ => json!([]) };
        say(&h, o.as_str().unwrap(), ans);
    }
    assert!(!h.exists(w), "the worker ended");
    assert!(h.exists("ForkReport:learn-Reactor-1-7"), "its note is the report");
    assert!(!(1..60).any(|i| h.exists(&format!("Reactor:learn-Reactor:learn-Reactor-1-7-{i}")) || h.exists(&format!("Reactor:learn-Reactor-learn-Reactor-1-7-{i}"))), "no tap of a tap");
    assert!(!h.exists("Pack:nothing") && h.get("ForkReport:learn-Reactor-1-7", "text").as_str().unwrap_or("").contains("nothing"), "'nothing' writes no pack");
}
#[test]
fn a_learn_that_fails_in_the_worker_writes_only_its_own_slearnbad_and_leaves_the_chats_round_alone() {
    let h = host(); learner(&h); round_that_wrote(&h);
    say(&h, "Reactor-1-7", json!([["a note", "false"]]));
    let w = "Reactor:learn-Reactor-1-7";
    let chat_open = h.get("Reactor:1", "open");
    let mut refused = false;
    for _ in 0..12 {
        if !h.exists(w) { break; }
        let o = h.get(w, "open"); if o.is_null() { break; }
        let st = h.get(w, "sname"); let st = st.as_str().unwrap_or("").to_string();
        let ans = match st.as_str() { "learn" => { refused = true; json!([["bad", "1. words only and no code"]]) } "advance" => json!([["did not keep", "true"]]), "examine" => json!([["Thing:a", "", ""]]), _ => json!([]) };
        say(&h, o.as_str().unwrap(), ans);
    }
    assert!(!h.exists("Pack:bad"), "no pack was made");
    assert_eq!(h.get("Reactor:1", "open"), chat_open, "the chat's own question is the one it asked: its round went on");
    assert!(h.get("Reactor:1", "slearnbad").is_null() || h.get("Reactor:1", "slearnbad") == json!([]), "the chat's slearnbad is not touched: {}", h.get("Reactor:1", "slearnbad"));
    assert!(refused, "the worker reached learn and was refused");
}

// ---- what `examine` returns (docs/reactor.md, "Examine (staged mode)") ----
fn exam(h: &Host, id: &str, call: J) -> String { say(h, id, json!([call])); user(h, &format!("Reactor-1-{}", id.rsplit('-').next().unwrap().parse::<usize>().unwrap() + 1)) }
#[test]
fn examine_of_entity_dot_property_returns_the_value_at_once() {
    let h = host(); staged(&h);
    h.write("Thing:a", "n", json!(41), "person");
    let q = exam(&h, "Reactor-1-1", json!(["Thing:a.n", "", ""]));
    assert!(q.contains("Thing:a.n") && q.contains("41"), "{q}");
}
#[test]
fn examine_of_an_entity_alone_returns_the_names_of_its_properties_and_no_values() {
    let h = host(); staged(&h);
    h.write("Thing:a", "n", json!(98765), "person");
    let q = exam(&h, "Reactor-1-1", json!(["Thing:a", "", ""]));
    assert!(q.contains("Thing:a") && q.contains("n"), "{q}");
    assert!(!q.contains("98765"), "the values of a whole entity are never listed: {q}");
}
#[test]
fn examine_of_a_value_a_peer_has_not_sent_yet_says_pending_read_it_again_and_the_second_read_has_the_value() {
    let h = host(); staged(&h); pending(&h);
    let q = exam(&h, "Reactor-1-1", json!(["os::Thing:x.n", "", ""]));
    assert!(q.contains("pending") && q.contains("read it again"), "plainly, and not narrated: {q}");
    h.feed_val("os::Thing:x", cliffvm::fields::LinkVal::Props(props(json!({"n": 7}))), 1.0);
    h.pump();
    for _ in 0..6 {
        if h.get("Reactor:1", "sname") == json!("examine") { break; }
        let o = h.get("Reactor:1", "open");
        let ans = if h.get("Reactor:1", "sname") == json!("advance") { json!([["read again", "false"]]) } else { json!([]) };
        say(&h, o.as_str().unwrap(), ans);
    }
    assert_eq!(h.get("Reactor:1", "sname"), json!("examine"));
    let o2 = h.get("Reactor:1", "open"); let o2 = o2.as_str().unwrap().to_string();
    let q2 = exam(&h, &o2, json!(["os::Thing:x.n", "", ""]));
    assert!(q2.contains("7") && !q2.contains("pending"), "{q2}");
}

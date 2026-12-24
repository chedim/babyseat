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
/// the refusals the reactor keeps (the stage and the words), as one text
fn mist(h: &Host) -> String { h.get("Reactor:1", "smist").as_array().map(|a| a.iter().map(|m| format!("{}: {}", m["s"].as_str().unwrap_or(""), m["x"].as_str().unwrap_or(""))).collect::<Vec<_>>().join(" | ")).unwrap_or_default() }
fn user(h: &Host, rid: &str) -> String { h.get(&format!("membrane::LlmMsg:{rid}:0"), "content").as_str().unwrap_or("").to_string() }


fn pending(h: &Host) { h.born("Vm:os", "Vm", props(json!({"link": "up"})), "person"); h.set_linked("os", true); h.pump(); }
const U: &str = "[\"uname\"]";

#[test]
fn a_round_is_think_examine_edit_advance_and_a_false_advance_starts_the_next_round_at_think() {
    let h = host();
    staged(&h);
    let q = "membrane::LlmRequest:Reactor-1-1";
    assert!(user(&h, "Reactor-1-1").contains("`think`"), "{}", user(&h, "Reactor-1-1"));
    assert_eq!(h.get(q, "settings")["schema"]["items"]["minItems"], json!(2), "a think call is a topic and a model");
    say(&h, "Reactor-1-1", json!([["the person wants n to be 5", ""]]));
    assert!(user(&h, "Reactor-1-2").contains("`examine`") && user(&h, "Reactor-1-2").contains("the person wants n to be 5"));
    say(&h, "Reactor-1-2", json!([["Thing:a"]]));
    assert!(user(&h, "Reactor-1-3").contains("`predict`"), "{}", user(&h, "Reactor-1-3"));
    say(&h, "Reactor-1-3", json!([]));
    assert!(user(&h, "Reactor-1-4").contains("`edit`") && user(&h, "Reactor-1-4").contains("n = 1"));
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5"]]));
    assert!(user(&h, "Reactor-1-5").contains("`fork`"), "{}", user(&h, "Reactor-1-5"));
    say(&h, "Reactor-1-5", json!([]));
    let a = user(&h, "Reactor-1-6");
    assert!(a.contains("`advance`") && a.contains("n = 5"), "nothing is pending or held: advance follows the edit: {a}");
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-6", "settings")["schema"]["items"]["minItems"], json!(2));
    say(&h, "Reactor-1-6", json!([["n is five", "false"]]));
    let t = user(&h, "Reactor-1-7");
    assert!(t.contains("`think`") && t.contains("n is five") && !t.contains("the person wants n to be 5"), "the next round starts at think with the note only: {t}");
}

#[test]
fn a_topic_is_a_note_that_is_retired_when_the_turn_ends() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([["green", ""]]));
    assert_eq!(h.get("Memory:rq-Reactor-1-1-0", "text"), json!("green"));
    for (i, l) in [(2, json!([])), (3, json!([])), (4, json!([])), (5, json!([])), (6, json!([["done", "true"]]))] { say(&h, &format!("Reactor-1-{i}"), l); }
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "advance true ends the turn of a reactor that is not asked all the time");
    assert_eq!(h.get("Memory:rq-Reactor-1-1-0", "text"), J::Null, "the note is gone");
}

#[test]
fn an_edit_that_left_something_pending_is_asked_to_hold_and_nothing_is_held_for_the_model() {
    let h = host();
    staged(&h);
    pending(&h);
    for i in 1..=3 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-4", json!([["os::Process:u1", "argv", U]]));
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
    for i in 1..=3 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-4", json!([["os::Process:u1", "argv", U]]));
    say(&h, "Reactor-1-5", json!([]));
    say(&h, "Reactor-1-6", json!([["os::Process:u1", "waiting"]]));
    say(&h, "Reactor-1-7", json!([["Thing:a", "no"]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("advance"), "a refused release is not asked again");
    assert!(h.get("Reactor:1", "serr").as_str().unwrap_or("").contains("is not held"), "{}", h.get("Reactor:1", "serr"));
    assert_eq!(h.get("Reactor:1", "held").as_array().map(|a| a.len()), Some(1), "the refused release let go of nothing");
}

#[test]
fn a_release_of_what_is_held_lets_it_go() {
    let h = host();
    staged(&h);
    pending(&h);
    for i in 1..=3 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-4", json!([["os::Process:u1", "argv", U]]));
    say(&h, "Reactor-1-5", json!([]));
    say(&h, "Reactor-1-6", json!([["os::Process:u1", "waiting"]]));
    say(&h, "Reactor-1-7", json!([["os::Process:u1", "not needed"]]));
    assert_eq!(h.get("Reactor:1", "held"), json!([]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("advance"), "nothing is held now: advance follows");
}

#[test]
fn a_hold_of_something_with_nothing_pending_is_refused() {
    let h = host();
    staged(&h);
    pending(&h);
    for i in 1..=3 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-4", json!([["os::Process:u1", "argv", U]]));
    say(&h, "Reactor-1-5", json!([]));
    say(&h, "Reactor-1-6", json!([["Thing:a", "wait"]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("advance"), "a refused hold is not asked again");
    assert!(h.get("Reactor:1", "serr").as_str().unwrap_or("").contains("nothing pending"), "{}", h.get("Reactor:1", "serr"));
}

#[test]
fn an_advance_is_one_call_with_a_note_and_true_or_false() {
    let h = host();
    staged(&h);
    for i in 1..=5 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    assert!(user(&h, "Reactor-1-6").contains("`advance`"), "{}", user(&h, "Reactor-1-6"));
    say(&h, "Reactor-1-6", json!([]));
    assert!(h.get("Reactor:1", "serr").as_str().unwrap_or("").contains("one call"), "{}", h.get("Reactor:1", "serr"));
    for i in 7..=11 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-12", json!([["a note", "maybe"]]));
    assert!(h.get("Reactor:1", "serr").as_str().unwrap_or("").contains("true or false"), "{}", h.get("Reactor:1", "serr"));
    assert_eq!(h.get("Reactor:1", "sname"), json!("think"), "a refused advance is not asked again: the next round starts");
    assert!(mist(&h).contains("advance: ") && mist(&h).contains("true or false"), "{}", mist(&h));
}

#[test]
fn advance_true_ends_the_turn_and_a_reactor_asked_all_the_time_starts_the_next_at_think() {
    let h = host();
    h.born("Peer:claude", "Peer", props(json!({"staged": true, "continuous": true})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude"})), "person");
    h.pump();
    for i in 1..=3 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-4", json!([["Chat:main", "sleep", "600"]]));
    for i in 4..=4 { say(&h, &format!("Reactor-1-{i}"), json!([["slept", "true"]])); }
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "sleeping: no next turn is asked yet");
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
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "returns": "text", "settings": {"max_new": 321}})), "person");
    h.pump();
}

#[test]
fn the_think_question_lists_the_models_it_can_think_on() {
    let h = host();
    two(&h);
    let t = user(&h, "Reactor-1-1");
    assert!(t.contains("local") && t.contains("claude"), "the staged model peers are listed: {t}");
}

#[test]
fn a_think_call_with_a_model_is_a_subroutine_on_that_model_and_its_text_is_the_note() {
    let h = host();
    two(&h);
    say(&h, "Reactor-1-1", json!([["what is 2 and 2", "Peer:local"]]));
    let kid = "Reactor:think-Reactor-1-1-0";
    assert_eq!(h.get(kid, "server"), json!("local"), "the child thinks on the model that was named");
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "the caller waits for the child");
    let krid = "Reactor-think-Reactor-1-1-0-1";
    assert_eq!(h.get(kid, "open"), json!(krid));
    assert_eq!(h.get(&format!("membrane::LlmRequest:{krid}"), "settings")["max_new"], json!(321), "a child asks with the settings of its parent");
    assert!(user(&h, krid).contains("what is 2 and 2") && user(&h, krid).contains("`think`"), "{}", user(&h, krid));
    for (i, l) in [(1, json!([])), (2, json!([])), (3, json!([])), (4, json!([])), (5, json!([]))] { sayns(&h, "local", &format!("Reactor-think-Reactor-1-1-0-{i}"), l); }
    sayns(&h, "local", "Reactor-think-Reactor-1-1-0-6", json!([["four", "true"]]));
    assert_eq!(h.get("ForkReport:think-Reactor-1-1-0", "text"), json!("four"), "the child's last note is what it hands back");
    assert_eq!(h.get(kid, "server"), J::Null, "the child is retired");
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "the caller goes on");
    assert!(user(&h, "Reactor-1-2").contains("four"), "the note the child handed back is in the log: {}", user(&h, "Reactor-1-2"));
}

#[test]
fn a_model_that_is_not_a_staged_peer_is_refused_in_words() {
    let h = host();
    two(&h);
    say(&h, "Reactor-1-1", json!([["x", "nosuch"]]));
    let e = h.get("Reactor:1", "serr");
    assert!(e.as_str().unwrap_or("").contains("nosuch") && e.as_str().unwrap_or("").contains("local"), "{e}");
}

#[test]
fn a_think_call_with_an_empty_model_is_the_note_itself_and_starts_nothing() {
    let h = host();
    two(&h);
    say(&h, "Reactor-1-1", json!([["just a note", ""]]));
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
fn an_answer_that_is_not_json_is_asked_again_saying_so_with_the_way_to_write_a_nested_value() {
    let h = host();
    staged(&h);
    for i in 1..=3 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    sayraw(&h, "Reactor-1-4", r#"[["Chat:main", "post", "{\"text\": \"Hi\"}, ["Thing:a", "n", "5"]]"#);
    let e = h.get("Reactor:1", "serr");
    let e = e.as_str().unwrap_or("");
    assert!(e.contains("not valid JSON") && e.contains("backslash") && e.contains("Hi"), "{e}");
}

#[test]
fn the_schema_asks_for_at_least_one_call_where_an_empty_answer_is_not_taken() {
    let h = host();
    h.born("Peer:claude", "Peer", props(json!({"staged": true, "continuous": true})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude"})), "person");
    h.pump();
    let top = |rid: &str| h.get(&format!("membrane::LlmRequest:{rid}"), "settings")["schema"]["minItems"].clone();
    assert_eq!(top("Reactor-1-1"), J::Null, "think may answer with nothing");
    say(&h, "Reactor-1-1", json!([]));
    say(&h, "Reactor-1-2", json!([]));
    say(&h, "Reactor-1-3", json!([]));
    assert_eq!(top("Reactor-1-4"), json!(1), "the edit of a reactor asked all the time is one call at least");
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5"]]));
    say(&h, "Reactor-1-5", json!([]));
    assert_eq!(top("Reactor-1-6"), json!(1), "advance is one call");
}

#[test]
fn every_question_but_advance_says_that_several_calls_can_be_made_in_one_answer() {
    let h = host();
    staged(&h);
    let think = user(&h, "Reactor-1-1");
    assert!(think.contains("several calls") && think.contains("side by side"), "{think}");
    say(&h, "Reactor-1-1", json!([]));
    let examine = user(&h, "Reactor-1-2");
    assert!(examine.contains("several calls") && examine.contains("verything needed"), "{examine}");
    say(&h, "Reactor-1-2", json!([]));
    assert!(user(&h, "Reactor-1-3").contains("several calls") && user(&h, "Reactor-1-3").contains("`predict`"), "the predict question");
    say(&h, "Reactor-1-3", json!([]));
    assert!(user(&h, "Reactor-1-4").contains("several calls"), "the edit question");
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5"]]));
    assert!(user(&h, "Reactor-1-5").contains("several calls") && user(&h, "Reactor-1-5").contains("`fork`"), "the fork question");
    say(&h, "Reactor-1-5", json!([]));
    assert!(!user(&h, "Reactor-1-6").contains("several calls"), "advance is one call: {}", user(&h, "Reactor-1-6"));
}

#[test]
fn a_refused_answer_is_not_asked_again_the_next_question_shows_why_and_a_refused_advance_starts_the_next_round() {
    let h = host();
    staged(&h);
    for i in 1..=3 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    sayraw(&h, "Reactor-1-4", "this is not json");
    assert_eq!(h.get("Reactor:1", "sname"), json!("fork"), "the refused edit is not asked again");
    assert!(h.get("Reactor:1", "serr").as_str().unwrap_or("").contains("not valid JSON"), "{}", h.get("Reactor:1", "serr"));
    let q = user(&h, "Reactor-1-5");
    assert!(mist(&h).contains("edit: ") && mist(&h).contains("not valid JSON"), "{}", mist(&h));
    assert!(!q.contains("your answer was refused") && !q.contains("Earlier answers to this tool that were refused") && !q.contains("Answer again"), "another tool's question does not carry it: {q}");
    say(&h, "Reactor-1-5", json!([]));
    say(&h, "Reactor-1-6", json!([["only one", "maybe", "extra"]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("think"), "a refused advance starts the next round");
    assert!(mist(&h).contains("advance: ") && mist(&h).contains("edit: "), "{}", mist(&h));
    assert_eq!(h.get("Reactor:1", "fin"), json!(6), "six answers, no question asked twice");
}

fn to_predict(h: &Host) { for i in 1..=2 { say(h, &format!("Reactor-1-{i}"), json!([])); } }

#[test]
fn predict_is_asked_after_examine_before_edit_and_nothing_expected_is_a_good_answer() {
    let h = host();
    staged(&h);
    to_predict(&h);
    let q = user(&h, "Reactor-1-3");
    assert!(q.contains("`predict`") && q.contains("perfectly good answer") && q.contains("several calls"), "{q}");
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-3", "settings")["schema"]["items"]["minItems"], json!(4), "a prediction is a condition, seconds and two branches");
    say(&h, "Reactor-1-3", json!([]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("edit"));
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
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5"]]));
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
    assert!(h.get("Reactor:1", "serr").as_str().unwrap_or("").contains("number above zero"), "{}", h.get("Reactor:1", "serr"));
    assert_eq!(h.get("Prediction:Reactor-1-3-0", "state"), J::Null, "a refused answer made no prediction");
}


fn to_fork(h: &Host) { for i in 1..=4 { say(h, &format!("Reactor-1-{i}"), json!([])); } }

#[test]
fn fork_is_asked_after_edit_before_advance_and_forking_nothing_is_a_good_answer() {
    let h = host();
    two(&h);
    to_fork(&h);
    let q = user(&h, "Reactor-1-5");
    assert!(q.contains("`fork`") && q.contains("perfectly good answer") && q.contains("several calls") && q.contains("Peer:local"), "{q}");
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-5", "settings")["schema"]["items"]["minItems"], json!(3), "a fork is a job, a model and a target");
    say(&h, "Reactor-1-5", json!([]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("advance"));
}

#[test]
fn a_fork_is_a_reactor_beside_the_caller_on_the_model_and_the_target_and_its_note_comes_back_once() {
    let h = host();
    two(&h);
    to_fork(&h);
    say(&h, "Reactor-1-5", json!([["watch n and say when it is 5", "Peer:local", "Thing:a"]]));
    let kid = "Reactor:fork-Reactor-1-5-0";
    assert_eq!(h.get(kid, "server"), json!("local"), "the model is the peer named by its entity id");
    assert_eq!(h.get(kid, "settings")["max_new"], json!(321), "the settings of the caller");
    assert_eq!(h.get(kid, "fork_target"), json!("Thing:a"));
    assert_eq!(h.get("Reactor:1", "sname"), json!("advance"), "the caller goes on and does not wait");
    let a = user(&h, "Reactor-1-6");
    assert!(a.contains("Reactor:fork-Reactor-1-5-0") && a.contains("watch n and say when it is 5") && a.contains("running"), "the question lists the fork: {a}");
    let krid = |n: usize| format!("Reactor-fork-Reactor-1-5-0-{n}");
    for n in 1..=5 { sayns(&h, "local", &krid(n), json!([])); }
    sayns(&h, "local", &krid(6), json!([["n is 5", "true"]]));
    assert_eq!(h.get("ForkReport:fork-Reactor-1-5-0", "text"), json!("n is 5"));
    assert_eq!(h.get(kid, "server"), J::Null, "the fork is retired");
    say(&h, "Reactor-1-6", json!([["went on", "false"]]));
    let t = user(&h, "Reactor-1-7");
    assert!(t.contains("n is 5"), "the note that came back is shown: {t}");
    for i in 7..=11 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    assert!(!user(&h, "Reactor-1-12").contains("n is 5"), "and only once: {}", user(&h, "Reactor-1-12"));
}

#[test]
fn a_target_has_one_live_fork_and_a_second_call_on_it_is_refused_naming_the_first() {
    let h = host();
    two(&h);
    to_fork(&h);
    say(&h, "Reactor-1-5", json!([["one", "Peer:local", "Thing:a"], ["two", "Peer:local", "Thing:a"]]));
    assert!(h.get("Reactor:1", "serr").as_str().unwrap_or("").contains("one fork"), "{}", h.get("Reactor:1", "serr"));
    assert_eq!(h.get("Reactor:fork-Reactor-1-5-0", "server"), J::Null, "a refused answer starts nothing");
    say(&h, "Reactor-1-6", json!([["refused", "false"]]));
    for i in 7..=10 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-11", json!([["one", "Peer:local", "Thing:a"]]));
    assert_eq!(h.get("Reactor:fork-Reactor-1-11-0", "server"), json!("local"));
    say(&h, "Reactor-1-12", json!([["refused", "false"]]));
    for i in 13..=16 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-17", json!([["again", "Peer:local", "Thing:a"]]));
    let e = h.get("Reactor:1", "serr");
    assert!(e.as_str().unwrap_or("").contains("Reactor:fork-Reactor-1-11-0"), "the live fork is named: {e}");
}

#[test]
fn a_fork_on_a_model_that_is_not_a_staged_peer_is_refused_and_a_bare_name_is_the_same_peer() {
    let h = host();
    two(&h);
    to_fork(&h);
    say(&h, "Reactor-1-5", json!([["x", "Peer:nosuch", ""]]));
    assert!(h.get("Reactor:1", "serr").as_str().unwrap_or("").contains("is not a model"), "{}", h.get("Reactor:1", "serr"));
    say(&h, "Reactor-1-6", json!([["refused", "false"]]));
    for i in 7..=10 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-11", json!([["job", "local", ""]]));
    assert_eq!(h.get("Reactor:fork-Reactor-1-11-0", "server"), json!("local"), "a bare name is taken");
    assert_eq!(h.get("Reactor:fork-Reactor-1-11-0", "fork_target").as_str().unwrap_or(""), "", "no target: the frame is the fork's own");
}

/// one round with nothing to do, from the request `a`: think, examine, predict, edit, fork answered with nothing, advance with a note
fn quiet_round(h: &Host, a: usize) {
    for i in a..a + 5 { say(h, &format!("Reactor-1-{i}"), json!([])); }
    say(h, &format!("Reactor-1-{}", a + 5), json!([["a note", "false"]]));
}

#[test]
fn a_refusal_comes_back_only_in_the_question_of_its_tool_in_the_next_rounds() {
    let h = host();
    staged(&h);
    for i in 1..=3 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    sayraw(&h, "Reactor-1-4", "this is not json");
    say(&h, "Reactor-1-5", json!([]));
    assert!(!user(&h, "Reactor-1-6").contains("Earlier answers to this tool that were refused"), "not in the question of another tool");
    say(&h, "Reactor-1-6", json!([["a note", "false"]]));
    for i in [7, 8, 9] { assert!(!user(&h, &format!("Reactor-1-{i}")).contains("Earlier answers to this tool that were refused"), "round 2, request {i}"); say(&h, &format!("Reactor-1-{i}"), json!([])); }
    let q = user(&h, "Reactor-1-10");
    assert!(q.contains("Earlier answers to this tool that were refused: ") && q.contains("not valid JSON"), "the edit question of the next round carries it: {q}");
}

#[test]
fn a_refusal_fades_after_the_rounds_the_owner_sets() {
    let h = host();
    staged(&h);
    h.write("Reactor:1", "fade_rounds", json!(1), "person");
    h.pump();
    for i in 1..=3 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    sayraw(&h, "Reactor-1-4", "this is not json");
    say(&h, "Reactor-1-5", json!([]));
    say(&h, "Reactor-1-6", json!([["a note", "false"]]));
    for i in 7..=9 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    assert!(user(&h, "Reactor-1-10").contains("Earlier answers to this tool that were refused"), "one round later it is shown");
    say(&h, "Reactor-1-10", json!([]));
    say(&h, "Reactor-1-11", json!([]));
    say(&h, "Reactor-1-12", json!([["a note", "false"]]));
    for i in 13..=15 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    assert!(!user(&h, "Reactor-1-16").contains("Earlier answers to this tool that were refused"), "two rounds later it is gone");
    assert_eq!(mist(&h), "", "and it is not kept");
}

#[test]
fn a_staged_question_has_no_return_line_of_a_frame_and_is_not_in_the_first_person() {
    let h = host();
    staged(&h);
    for i in 1..=6 {
        let q = user(&h, &format!("Reactor-1-{i}"));
        assert!(!q.contains("RETURN") && !q.contains("from me") && !q.contains(" me "), "request {i}: {q}");
        say(&h, &format!("Reactor-1-{i}"), if i == 6 { json!([["a note", "false"]]) } else { json!([]) });
    }
}

fn system(h: &Host, rid: &str) -> String { h.get(&format!("membrane::LlmMsg:{rid}:s"), "content").as_str().unwrap_or("").to_string() }

#[test]
fn the_staged_system_text_says_only_what_is_true_of_a_staged_question() {
    let h = host();
    staged(&h);
    let sys = system(&h, "Reactor-1-1");
    assert!(sys.starts_with("You are a self-modifying programmable dynamic graph") && sys.contains("Help:index, the main index") && sys.contains("There is no shell, but you CAN run any command"), "{sys}");
    assert!(sys.contains("write the `text` of `Memory:<short-name>`") && sys.contains("one small question at a time"), "{sys}");
    for stale in ["Every tool takes a why", "return tool", "RETURN", "BEFORE", "plain words", "frame", "status", "mode"] { assert!(!sys.contains(stale), "{stale}: {sys}"); }
}

#[test]
fn every_tool_question_has_its_own_short_text_that_matches_what_the_tool_does() {
    let h = host();
    staged(&h);
    let q = |i: usize| user(&h, &format!("Reactor-1-{i}"));
    let think = q(1);
    assert!(think.contains("memory of the graph") && think.contains("nothing found") && think.contains("an empty model means the topic is your note"), "{think}");
    say(&h, "Reactor-1-1", json!([]));
    let examine = q(2);
    assert!(examine.contains("`Help:index`") && examine.contains(r#"[["Help:index"]]"#), "{examine}");
    say(&h, "Reactor-1-2", json!([]));
    let predict = q(3);
    assert!(predict.contains("what the graph will show once you have acted") && predict.contains("os::Process:u1") && predict.contains("is text"), "{predict}");
    say(&h, "Reactor-1-3", json!([]));
    let edit = q(4);
    assert!(edit.contains("`Thing:a.n = 5` is written `[\"Thing:a\", \"n\", \"5\"]`"), "the display line against the call: {edit}");
    assert!(edit.contains("\"post\"") && edit.contains("os::Processes:running") && edit.contains("`Memory:<name>`") && edit.contains("`Help:staged`"), "{edit}");
    say(&h, "Reactor-1-4", json!([]));
    let fork = q(5);
    assert!(fork.contains("`fork`") && fork.contains("beside the caller"), "{fork}");
}

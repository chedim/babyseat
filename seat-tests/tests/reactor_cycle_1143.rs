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
    assert!(user(&h, "Reactor-1-3").contains("`edit`") && user(&h, "Reactor-1-3").contains("n = 1"));
    say(&h, "Reactor-1-3", json!([["Thing:a", "n", "5"]]));
    let a = user(&h, "Reactor-1-4");
    assert!(a.contains("`advance`") && a.contains("n = 5"), "nothing is pending or held: advance follows the edit: {a}");
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-4", "settings")["schema"]["items"]["minItems"], json!(2));
    say(&h, "Reactor-1-4", json!([["n is five", "false"]]));
    let t = user(&h, "Reactor-1-5");
    assert!(t.contains("`think`") && t.contains("n is five") && !t.contains("the person wants n to be 5"), "the next round starts at think with the note only: {t}");
}

#[test]
fn a_topic_is_a_note_that_is_retired_when_the_turn_ends() {
    let h = host();
    staged(&h);
    say(&h, "Reactor-1-1", json!([["green", ""]]));
    assert_eq!(h.get("Memory:rq-Reactor-1-1-0", "text"), json!("green"));
    for (i, l) in [(2, json!([])), (3, json!([])), (4, json!([["done", "true"]]))] { say(&h, &format!("Reactor-1-{i}"), l); }
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "advance true ends the turn of a reactor that is not asked all the time");
    assert_eq!(h.get("Memory:rq-Reactor-1-1-0", "text"), J::Null, "the note is gone");
}

#[test]
fn an_edit_that_left_something_pending_is_asked_to_hold_and_nothing_is_held_for_the_model() {
    let h = host();
    staged(&h);
    pending(&h);
    for i in 1..=2 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-3", json!([["os::Process:u1", "argv", U]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("hold"), "what the edit left pending is asked to be held");
    assert_eq!(h.get("Reactor:1", "held"), json!([]), "the seat holds nothing on its own");
    say(&h, "Reactor-1-4", json!([["os::Process:u1", "waiting for uname"]]));
    assert_eq!(h.get("Reactor:1", "held"), json!([{"t": "os::Process:u1", "c": "waiting for uname"}]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("release"), "something is held: release is asked");
}

#[test]
fn a_release_lets_go_of_what_is_held_and_one_that_is_not_held_is_refused() {
    let h = host();
    staged(&h);
    pending(&h);
    for i in 1..=2 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-3", json!([["os::Process:u1", "argv", U]]));
    say(&h, "Reactor-1-4", json!([["os::Process:u1", "waiting"]]));
    say(&h, "Reactor-1-5", json!([["Thing:a", "no"]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("advance"), "a refused release is not asked again");
    assert!(h.get("Reactor:1", "serr").as_str().unwrap_or("").contains("is not held"), "{}", h.get("Reactor:1", "serr"));
    assert_eq!(h.get("Reactor:1", "held").as_array().map(|a| a.len()), Some(1), "the refused release let go of nothing");
}

#[test]
fn a_release_of_what_is_held_lets_it_go() {
    let h = host();
    staged(&h);
    pending(&h);
    for i in 1..=2 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-3", json!([["os::Process:u1", "argv", U]]));
    say(&h, "Reactor-1-4", json!([["os::Process:u1", "waiting"]]));
    say(&h, "Reactor-1-5", json!([["os::Process:u1", "not needed"]]));
    assert_eq!(h.get("Reactor:1", "held"), json!([]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("advance"), "nothing is held now: advance follows");
}

#[test]
fn a_hold_of_something_with_nothing_pending_is_refused() {
    let h = host();
    staged(&h);
    pending(&h);
    for i in 1..=2 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-3", json!([["os::Process:u1", "argv", U]]));
    say(&h, "Reactor-1-4", json!([["Thing:a", "wait"]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("advance"), "a refused hold is not asked again");
    assert!(h.get("Reactor:1", "serr").as_str().unwrap_or("").contains("nothing pending"), "{}", h.get("Reactor:1", "serr"));
}

#[test]
fn an_advance_is_one_call_with_a_note_and_true_or_false() {
    let h = host();
    staged(&h);
    for i in 1..=3 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    assert!(user(&h, "Reactor-1-4").contains("`advance`"), "{}", user(&h, "Reactor-1-4"));
    say(&h, "Reactor-1-4", json!([]));
    assert!(h.get("Reactor:1", "serr").as_str().unwrap_or("").contains("one call"), "{}", h.get("Reactor:1", "serr"));
    for i in 5..=7 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-8", json!([["a note", "maybe"]]));
    assert!(h.get("Reactor:1", "serr").as_str().unwrap_or("").contains("true or false"), "{}", h.get("Reactor:1", "serr"));
    assert_eq!(h.get("Reactor:1", "sname"), json!("think"), "a refused advance is not asked again: the next round starts");
    let t = user(&h, "Reactor-1-9");
    assert!(t.contains("your answer was refused") && t.contains("true or false"), "{t}");
}

#[test]
fn advance_true_ends_the_turn_and_a_reactor_asked_all_the_time_starts_the_next_at_think() {
    let h = host();
    h.born("Peer:claude", "Peer", props(json!({"staged": true, "continuous": true})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude"})), "person");
    h.pump();
    for i in 1..=2 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-3", json!([["Chat:main", "sleep", "600"]]));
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
    say(&h, "Reactor-1-1", json!([["what is 2 and 2", "local"]]));
    let kid = "Reactor:think-Reactor-1-1-0";
    assert_eq!(h.get(kid, "server"), json!("local"), "the child thinks on the model that was named");
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "the caller waits for the child");
    let krid = "Reactor-think-Reactor-1-1-0-1";
    assert_eq!(h.get(kid, "open"), json!(krid));
    assert_eq!(h.get(&format!("membrane::LlmRequest:{krid}"), "settings")["max_new"], json!(321), "a child asks with the settings of its parent");
    assert!(user(&h, krid).contains("what is 2 and 2") && user(&h, krid).contains("`think`"), "{}", user(&h, krid));
    for (i, l) in [(1, json!([])), (2, json!([])), (3, json!([]))] { sayns(&h, "local", &format!("Reactor-think-Reactor-1-1-0-{i}"), l); }
    sayns(&h, "local", "Reactor-think-Reactor-1-1-0-4", json!([["four", "true"]]));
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
    for i in 1..=2 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    sayraw(&h, "Reactor-1-3", r#"[["Chat:main", "post", "{\"text\": \"Hi\"}, ["Thing:a", "n", "5"]]"#);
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
    assert_eq!(top("Reactor-1-3"), json!(1), "the edit of a reactor asked all the time is one call at least");
    say(&h, "Reactor-1-3", json!([["Thing:a", "n", "5"]]));
    assert_eq!(top("Reactor-1-4"), json!(1), "advance is one call");
}

#[test]
fn every_question_but_advance_says_that_several_calls_can_be_made_in_one_answer() {
    let h = host();
    staged(&h);
    let think = user(&h, "Reactor-1-1");
    assert!(think.contains("several calls") && think.contains("side by side"), "{think}");
    say(&h, "Reactor-1-1", json!([]));
    let examine = user(&h, "Reactor-1-2");
    assert!(examine.contains("several calls") && examine.contains("everything I need"), "{examine}");
    say(&h, "Reactor-1-2", json!([]));
    assert!(user(&h, "Reactor-1-3").contains("several calls"), "the edit question");
    say(&h, "Reactor-1-3", json!([["Thing:a", "n", "5"]]));
    assert!(!user(&h, "Reactor-1-4").contains("several calls"), "advance is one call: {}", user(&h, "Reactor-1-4"));
}

#[test]
fn a_refused_answer_is_not_asked_again_the_next_question_shows_why_and_a_refused_advance_starts_the_next_round() {
    let h = host();
    staged(&h);
    for i in 1..=2 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    sayraw(&h, "Reactor-1-3", "this is not json");
    assert_eq!(h.get("Reactor:1", "sname"), json!("advance"), "the refused edit is not asked again");
    assert!(h.get("Reactor:1", "serr").as_str().unwrap_or("").contains("not valid JSON"), "{}", h.get("Reactor:1", "serr"));
    let q = user(&h, "Reactor-1-4");
    assert!(q.contains("- edit") && q.contains("your answer was refused") && q.contains("not valid JSON"), "the log of the turn says it: {q}");
    assert!(!q.contains("Answer again"), "{q}");
    say(&h, "Reactor-1-4", json!([["only one", "maybe", "extra"]]));
    assert_eq!(h.get("Reactor:1", "sname"), json!("think"), "a refused advance starts the next round");
    let n = user(&h, "Reactor-1-5");
    assert!(n.contains("your answer was refused"), "the refusal is the note of the next round: {n}");
    assert_eq!(h.get("Reactor:1", "fin"), json!(4), "four answers, no question asked twice");
}

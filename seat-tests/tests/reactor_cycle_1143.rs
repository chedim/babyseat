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
    assert_eq!(h.get("Reactor:1", "sname"), json!("release"));
    assert!(h.get("Reactor:1", "serr").as_str().unwrap_or("").contains("is not held"), "{}", h.get("Reactor:1", "serr"));
    say(&h, "Reactor-1-6", json!([["os::Process:u1", "not needed"]]));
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
    assert_eq!(h.get("Reactor:1", "sname"), json!("hold"));
    assert!(h.get("Reactor:1", "serr").as_str().unwrap_or("").contains("nothing pending"), "{}", h.get("Reactor:1", "serr"));
}

#[test]
fn an_advance_is_one_call_with_a_note_and_true_or_false() {
    let h = host();
    staged(&h);
    for i in 1..=3 { say(&h, &format!("Reactor-1-{i}"), json!([])); }
    say(&h, "Reactor-1-4", json!([]));
    assert!(user(&h, "Reactor-1-5").contains("Your last answer failed") && user(&h, "Reactor-1-5").contains("`advance`"), "{}", user(&h, "Reactor-1-5"));
    say(&h, "Reactor-1-5", json!([["a note", "maybe"]]));
    let t = user(&h, "Reactor-1-6");
    assert!(t.contains("Your last answer failed") && t.contains("true or false"), "{t}");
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

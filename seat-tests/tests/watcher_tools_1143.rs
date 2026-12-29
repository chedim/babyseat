//! The watchers' two field tools (#1143, docs/phase.md "Two field tools"): a run of `ChatReply` (a `Define` phase, as `Default`) offers `examine` and `edit`; a model that calls them gets the answers and is asked again, and the run ends with its JSON object. The model is FAKE (the claude peer's reply is fed by the test); every pack is the real one.
mod common;
use cliffvm::fields::LinkVal;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn pack(n: &str) -> String { std::fs::read_to_string(repo().join(format!("membrane/packs/{n}.c1f"))).unwrap_or_else(|e| panic!("{n}.c1f: {e}")) }
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
type Time = Arc<AtomicU64>;
fn at_time(c: &Time, t: f64) { c.store(t.to_bits(), Ordering::SeqCst); }
const T0: f64 = 1_800_000_000.0;
const CHAT: &str = "membrane::Chat:main";

/// a seat of the packs the slice reads and writes, started the real way (the root of trust grants the packs that need it), with a chat that has a model (`server`) or none
fn world(server: Option<&str>) -> (Host, Time) {
    let c: Time = Arc::new(AtomicU64::new(T0.to_bits()));
    let store = std::env::temp_dir().join(format!("mind-{}-{}.sqlite3", std::process::id(), common::unique()));
    (open_world(&store, &c, server, true), c)
}
/// the seat on a store: a first start makes the chat, a restart finds it there
fn open_world(store: &std::path::Path, c: &Time, server: Option<&str>, fresh: bool) -> Host {
    let cc = c.clone();
    let mut o = Options::new(Some(store.to_string_lossy().to_string()));
    o.effects = true;
    o.clock = Box::new(move || f64::from_bits(cc.load(Ordering::SeqCst)));
    let h = Host::open(o).unwrap();
    h.load_app(&repo().join("membrane/packs/boot.c1f"), true).unwrap();
    for n in ["entity", "fs", "edit", "fetch", "sql", "store", "door", "door_tools", "semtext", "mentions", "router", "chat", "llm", "cron", "time", "peer", "llm_peer", "phase", "link", "reactor", "mind", "chatreply"] {
        h.load_pack(n, &pack(n)).unwrap_or_else(|e| panic!("pack {n}: {e}"));
    }
    h.load_pack("thing", "PACK thing 1\nPROP Thing.n: number\nPROP Thing.label: text\n").unwrap();
    h.load_pack("mood", "PACK mood 1\n").unwrap();   // the face reads the mood by name only here: a stub keeps the vector and embedding packs out of this test
    h.load_pack("face", &pack("face")).unwrap_or_else(|e| panic!("pack face: {e}"));
    if !fresh { h.load_stored_entities(); }
    h.rebuild();
    if fresh {
        let mut chat = props(json!({"name": "main"}));
        if let Some(s) = server { chat.insert("server".into(), json!(s)); chat.insert("settings".into(), json!({"max_new": 7})); }
        h.born(CHAT, "Chat", chat, "person");
        h.pump();
    }
    cliffvm::host::boot_started(&h, &Map::new(), true);
    h.pump();
    h
}
fn feed(h: &Host, rid: &str, state: &str, text: Option<String>) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!(state)); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!("stop"));
    if state == "error" { reply.insert("error".into(), json!("it broke")); }
    h.feed_val(&format!("claude::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.pump();
    h.feed_val(&format!("claude::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": text.clone().unwrap_or_default()}))), 1.0);
    h.pump();
}
fn feed_calls(h: &Host, rid: &str, calls: J) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!("done")); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!("tool_calls"));
    reply.insert("tool_calls".into(), calls);
    h.feed_val(&format!("claude::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.pump();
    h.feed_val(&format!("claude::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": ""}))), 1.0);
    h.pump();
}
fn message(h: &Host, id: &str, text: &str, at: f64) {
    let m = format!("membrane::Chat:main:message:{id}");
    h.born(&m, "ChatMessage", props(json!({"text": text, "at": at})), "person");
    let mut w = h.get(CHAT, "waiting").as_array().cloned().unwrap_or_default(); w.push(json!(m));
    h.write(CHAT, "waiting", json!(w), "person");
    h.pump();
}
const KEY: &str = "100-q1";
fn rid0() -> String { format!("ph-Phase-ChatReply-{KEY}") }
fn rid1() -> String { format!("{}-t1", rid0()) }
/// a call as the claude peer publishes it (graphlink-claude `handler.rs`): `{name, arguments}`
fn call(_id: &str, name: &str, args: J) -> J { json!({"name": name, "arguments": args}) }
fn tool_names(h: &Host, rid: &str) -> Vec<String> {
    (0..8).filter_map(|i| { let id = format!("membrane::LlmTool:{rid}:{i}"); if h.exists(&id) { h.get(&id, "spec")["function"]["name"].as_str().map(|s| s.to_string()) } else { None } }).collect()
}
/// the messages of a request, in order: (role, content)
fn thread(h: &Host, rid: &str) -> Vec<(String, String)> {
    h.get(&format!("membrane::LlmRequest:{rid}"), "messages").as_array().cloned().unwrap_or_default().iter()
        .map(|m| { let m = m.as_str().unwrap(); (h.get(m, "role").as_str().unwrap_or("").to_string(), h.get(m, "content").as_str().unwrap_or("").to_string()) }).collect()
}
fn thing(h: &Host) { h.born("Thing:a", "Thing", props(json!({"n": 3, "label": "hello"})), "person"); h.pump(); }

#[test]
fn a_run_of_a_watcher_offers_examine_and_edit() {
    let (h, _c) = world(Some("claude"));
    message(&h, KEY, "what is in Thing:a?", T0 - 1.0);
    assert!(h.exists(&format!("membrane::LlmRequest:{}", rid0())), "the chat's phase asks the model");
    assert_eq!(tool_names(&h, &rid0()), vec!["examine".to_string(), "edit".to_string()], "the two field tools and nothing else");
}

#[test]
fn examine_answers_the_properties_of_an_entity_and_the_model_is_asked_again_with_the_call_and_its_answer() {
    let (h, _c) = world(Some("claude"));
    thing(&h);
    message(&h, KEY, "what is in Thing:a?", T0 - 1.0);
    feed_calls(&h, &rid0(), json!([call("c1", "examine", json!({"id": "Thing:a"}))]));
    assert!(h.exists(&format!("membrane::LlmRequest:{}", rid1())), "asked again after the tool's answer: {:?}", h.get("Phase:ChatReply:100-q1", "err"));
    let t = thread(&h, &rid1());
    let roles: Vec<&str> = t.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(roles, vec!["system", "user", "assistant", "tool"], "the page, the call, its answer: {t:?}");
    assert!(t[3].1.contains("n = 3") && t[3].1.contains("label = hello"), "the properties, a line each: {:?}", t[3].1);
    assert_eq!(tool_names(&h, &rid1()), vec!["examine".to_string(), "edit".to_string()], "the tools stay");
    assert!(!h.get("Phase:ChatReply:100-q1", "answered").as_bool().unwrap_or(false), "the run goes on");
}

#[test]
fn a_bare_class_name_lists_the_ids_of_its_entities_and_an_entity_that_is_not_there_is_absent() {
    let (h, _c) = world(Some("claude"));
    thing(&h);
    message(&h, KEY, "what is there?", T0 - 1.0);
    feed_calls(&h, &rid0(), json!([call("c1", "examine", json!({"id": "Thing"})), call("c2", "examine", json!({"id": "Thing:zzz"}))]));
    let t = thread(&h, &rid1());
    let tools: Vec<&String> = t.iter().filter(|x| x.0 == "tool").map(|x| &x.1).collect();
    assert_eq!(tools.len(), 2, "one answer for each call: {t:?}");
    assert!(tools[0].contains("Thing:a"), "{:?}", tools[0]);
    assert!(tools[1].starts_with("absent"), "{:?}", tools[1]);
}

#[test]
fn edit_writes_one_property_and_answers_ok_and_a_write_to_a_new_entity_makes_it() {
    let (h, _c) = world(Some("claude"));
    thing(&h);
    message(&h, KEY, "set it", T0 - 1.0);
    feed_calls(&h, &rid0(), json!([call("c1", "edit", json!({"id": "Thing:a", "prop": "n", "value": 7})), call("c2", "edit", json!({"id": "Thing:new", "prop": "label", "value": "made"}))]));
    assert_eq!(h.get("Thing:a", "n"), json!(7), "written");
    assert_eq!(h.get("Thing:new", "label"), json!("made"), "made by the write");
    let t = thread(&h, &rid1());
    let tools: Vec<&String> = t.iter().filter(|x| x.0 == "tool").map(|x| &x.1).collect();
    assert_eq!(tools.len(), 2, "{t:?}");
    assert!(tools.iter().all(|x| x.as_str() == "ok"), "{tools:?}");
}

#[test]
fn a_refused_write_is_the_tools_answer_in_the_words_of_the_refusal_and_nothing_is_stored() {
    let (h, _c) = world(Some("claude"));
    thing(&h);
    message(&h, KEY, "set it", T0 - 1.0);
    feed_calls(&h, &rid0(), json!([call("c1", "edit", json!({"id": "Thing:a", "prop": "nonesuch", "value": 1})), call("c2", "edit", json!({"id": "Thing:a", "prop": "n", "value": "not a number"}))]));
    let t = thread(&h, &rid1());
    let tools: Vec<&String> = t.iter().filter(|x| x.0 == "tool").map(|x| &x.1).collect();
    assert_eq!(tools.len(), 2, "{t:?}");
    assert!(tools[0].contains("is declared by no class of the entity"), "the declared-write refusal: {:?}", tools[0]);
    assert!(tools[1].contains("refused"), "a value of the wrong type is refused too: {:?}", tools[1]);
    assert_eq!(h.get("Thing:a", "n"), json!(3), "nothing stored");
}

#[test]
fn after_the_tools_the_run_ends_with_its_json_object_and_the_reply_reaches_the_person() {
    let (h, _c) = world(Some("claude"));
    thing(&h);
    message(&h, KEY, "what is n of Thing:a?", T0 - 1.0);
    feed_calls(&h, &rid0(), json!([call("c1", "examine", json!({"id": "Thing:a"}))]));
    feed(&h, &rid1(), "done", Some(json!({"text": "it is 3"}).to_string()));
    let m = "membrane::Chat:main:message:1799999999000-r";
    assert!(h.exists(m), "the reply landed: {:?} {:?}", h.get("Phase:ChatReply:100-q1", "err"), h.get(CHAT, "refused"));
    assert_eq!(h.get(m, "text"), json!("it is 3"));
    assert_eq!(h.get("Phase:ChatReply:100-q1", "answered"), json!(true));
    assert_eq!(h.get("Phase:ChatReply:100-q1", "err"), J::Null);
}

#[test]
fn an_edit_that_names_no_entity_or_no_class_is_answered_by_the_tool_in_its_own_words() {
    let (h, _c) = world(Some("claude"));
    thing(&h);
    message(&h, KEY, "set", T0 - 1.0);
    feed_calls(&h, &rid0(), json!([call("c1", "edit", json!({"id": "garbage", "prop": "n", "value": 1})), call("c2", "edit", json!({"id": "Nope:x", "prop": "n", "value": 1})), call("c3", "edit", json!({"id": "Thing:b", "prop": "zzz", "value": 1}))]));
    let t = thread(&h, &rid1());
    let tools: Vec<&String> = t.iter().filter(|x| x.0 == "tool").map(|x| &x.1).collect();
    assert_eq!(tools.len(), 3, "an answer for each call: {t:?}");
    assert!(tools[0].contains("an id is Class:key"), "{:?}", tools[0]);
    assert!(tools[1].contains("Nope"), "a class that does not exist: the refusal of the constructor: {:?}", tools[1]);
    assert!(tools[2].contains("declared by no class"), "a new entity of a class that does not declare the prop: {:?}", tools[2]);
}

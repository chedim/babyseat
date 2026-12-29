//! The watchers' four field tools (#1143, docs/phase.md "Four field tools"): a run of `ChatReply` (a `Define` phase, as `Default`) offers `examine`, `create`, `edit` and `delete`; a model that calls them gets the answers and is asked again, and the run ends with its JSON object. The model is FAKE (the claude peer's reply is fed by the test); every pack is the real one.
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

const FOUR: [&str; 4] = ["examine", "create", "edit", "delete"];
/// the answers of a request's tool calls, in order
fn answers(h: &Host, rid: &str) -> Vec<String> { thread(h, rid).into_iter().filter(|x| x.0 == "tool").map(|x| x.1).collect() }

#[test]
fn a_run_of_a_watcher_offers_the_four_graph_tools() {
    let (h, _c) = world(Some("claude"));
    message(&h, KEY, "what is in Thing:a?", T0 - 1.0);
    assert!(h.exists(&format!("membrane::LlmRequest:{}", rid0())), "the chat's phase asks the model");
    assert_eq!(tool_names(&h, &rid0()), FOUR.iter().map(|x| x.to_string()).collect::<Vec<_>>(), "the four graph tools and nothing else");
}

#[test]
fn examine_answers_every_property_of_an_entity_and_the_model_is_asked_again_with_the_call_and_its_answer() {
    let (h, _c) = world(Some("claude"));
    thing(&h);
    message(&h, KEY, "what is in Thing:a?", T0 - 1.0);
    feed_calls(&h, &rid0(), json!([call("c1", "examine", json!({"id": "Thing:a"}))]));
    assert!(h.exists(&format!("membrane::LlmRequest:{}", rid1())), "asked again after the tool's answer: {:?}", h.get("Phase:ChatReply:100-q1", "err"));
    let t = thread(&h, &rid1());
    let roles: Vec<&str> = t.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(roles, vec!["system", "user", "assistant", "tool"], "the page, the call, its answer: {t:?}");
    assert!(t[3].1.contains("n = 3") && t[3].1.contains("label = hello"), "the properties, a line each: {:?}", t[3].1);
    assert_eq!(tool_names(&h, &rid1()), FOUR.iter().map(|x| x.to_string()).collect::<Vec<_>>(), "the tools stay");
    assert!(!h.get("Phase:ChatReply:100-q1", "answered").as_bool().unwrap_or(false), "the run goes on");
}

#[test]
fn a_bare_class_name_lists_the_ids_of_its_entities_and_an_entity_that_is_not_there_is_absent() {
    let (h, _c) = world(Some("claude"));
    thing(&h);
    message(&h, KEY, "what is there?", T0 - 1.0);
    feed_calls(&h, &rid0(), json!([call("c1", "examine", json!({"id": "Thing"})), call("c2", "examine", json!({"id": "Thing:zzz"}))]));
    let tools = answers(&h, &rid1());
    assert_eq!(tools.len(), 2, "one answer for each call: {tools:?}");
    assert!(tools[0].contains("Thing:a"), "{:?}", tools[0]);
    assert!(tools[1].starts_with("absent"), "{:?}", tools[1]);
}

#[test]
fn create_makes_an_entity_with_its_properties_in_one_call_and_an_entity_that_is_there_answers_exists() {
    let (h, _c) = world(Some("claude"));
    thing(&h);
    message(&h, KEY, "make it", T0 - 1.0);
    feed_calls(&h, &rid0(), json!([call("c1", "create", json!({"id": "Thing:new", "props": {"n": 5, "label": "made"}})), call("c2", "create", json!({"id": "Thing:a", "props": {"n": 9}}))]));
    assert_eq!(h.get("Thing:new", "n"), json!(5), "made with its properties");
    assert_eq!(h.get("Thing:new", "label"), json!("made"));
    assert_eq!(h.get("Thing:a", "n"), json!(3), "an entity that is there is not touched");
    let tools = answers(&h, &rid1());
    assert_eq!(tools, vec!["ok".to_string(), "exists".to_string()], "{tools:?}");
}

#[test]
fn edit_writes_the_properties_of_an_entity_that_is_there_in_one_call_and_an_entity_that_is_not_answers_absent() {
    let (h, _c) = world(Some("claude"));
    thing(&h);
    message(&h, KEY, "set it", T0 - 1.0);
    feed_calls(&h, &rid0(), json!([call("c1", "edit", json!({"id": "Thing:a", "props": {"n": 7, "label": "changed"}})), call("c2", "edit", json!({"id": "Thing:none", "props": {"n": 1}}))]));
    assert_eq!(h.get("Thing:a", "n"), json!(7), "written");
    assert_eq!(h.get("Thing:a", "label"), json!("changed"), "both properties of the call");
    assert!(!h.exists("Thing:none"), "edit makes nothing");
    let tools = answers(&h, &rid1());
    assert_eq!(tools, vec!["ok".to_string(), "absent".to_string()], "{tools:?}");
}

#[test]
fn a_refused_write_is_the_tools_answer_in_the_words_of_the_refusal_and_the_engine_stores_none_of_that_call() {
    let (h, _c) = world(Some("claude"));
    thing(&h);
    message(&h, KEY, "set it", T0 - 1.0);
    feed_calls(&h, &rid0(), json!([call("c1", "edit", json!({"id": "Thing:a", "props": {"n": 8, "nonesuch": 1}})), call("c2", "edit", json!({"id": "Thing:a", "props": {"n": "not a number"}}))]));
    let tools = answers(&h, &rid1());
    assert_eq!(tools.len(), 2, "{tools:?}");
    assert!(tools[0].contains("is declared by no class of the entity"), "the declared-write refusal: {:?}", tools[0]);
    assert!(tools[1].contains("refused"), "a value of the wrong type is refused too: {:?}", tools[1]);
    assert_eq!(h.get("Thing:a", "n"), json!(3), "the run is undone whole: the good property of the refused call is not stored either");
}

#[test]
fn delete_removes_an_entity_and_a_later_examine_says_absent() {
    let (h, _c) = world(Some("claude"));
    thing(&h);
    message(&h, KEY, "drop it", T0 - 1.0);
    feed_calls(&h, &rid0(), json!([call("c1", "delete", json!({"id": "Thing:a"})), call("c2", "delete", json!({"id": "Thing:a"}))]));
    assert!(!h.exists("Thing:a"), "removed");
    let tools = answers(&h, &rid1());
    assert_eq!(tools[0], "ok", "{tools:?}");
    feed_calls(&h, &rid1(), json!([call("c3", "examine", json!({"id": "Thing:a"}))]));
    let rid2 = format!("{}-t2", rid0());
    let later = answers(&h, &rid2);
    assert!(later.last().map_or(false, |x| x.starts_with("absent")), "a later examine says absent: {later:?}");
}

#[test]
fn a_model_that_creates_an_entity_of_a_peer_writes_it_as_it_is() {
    let (h, _c) = world(Some("claude"));
    h.set_linked("os", true);
    message(&h, KEY, "run uname", T0 - 1.0);
    feed_calls(&h, &rid0(), json!([call("c1", "create", json!({"id": "os::Process:u1", "props": {"command": ["uname", "-a"]}}))]));
    let tools = answers(&h, &rid1());
    assert_eq!(tools.len(), 1, "{tools:?}");
    assert!(!tools[0].contains("refused") && !tools[0].contains("an id is"), "a peer's entity is written as it is, its owner answers (the write itself is the slow tier's, os_peer_1143): {:?}", tools[0]);
    let (a, b, _t) = h.link_notices();
    let asked: Vec<J> = a.into_iter().chain(b).collect();
    assert!(asked.iter().any(|w| w.to_string().contains("os::#meta:Process:u1")), "the seat asks the peer, its owner, for the names of the entity: {asked:?}");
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
fn a_call_that_names_no_entity_or_no_class_is_answered_by_the_tool_in_its_own_words() {
    let (h, _c) = world(Some("claude"));
    thing(&h);
    message(&h, KEY, "set", T0 - 1.0);
    feed_calls(&h, &rid0(), json!([call("c1", "edit", json!({"id": "garbage", "props": {"n": 1}})), call("c2", "create", json!({"id": "Nope:x", "props": {"n": 1}})), call("c3", "create", json!({"id": "Thing:b", "props": {"zzz": 1}})), call("c4", "create", json!({"id": "Thing:c"})), call("c5", "delete", json!({"id": "Thing:gone"}))]));
    let tools = answers(&h, &rid1());
    assert_eq!(tools.len(), 5, "an answer for each call: {tools:?}");
    assert!(tools[0].contains("an id is Class:key"), "{:?}", tools[0]);
    assert!(tools[1].contains("Nope"), "a class that does not exist: the refusal of the constructor: {:?}", tools[1]);
    assert!(tools[2].contains("declared by no class"), "a class that does not declare the prop: {:?}", tools[2]);
    assert!(tools[3].contains("props"), "a create with no properties says what it needs: {:?}", tools[3]);
    assert_eq!(tools[4], "absent", "{:?}", tools[4]);
    assert!(!h.exists("Thing:b"), "a refused create leaves nothing");
}

/// the page has no history, so the run reads the thread with its own tool: an earlier message of the chat is an entity with its text, and the chat entity lists its members
#[test]
fn the_run_reads_the_thread_of_the_chat_with_examine() {
    let (h, _c) = world(Some("claude"));
    message(&h, KEY, "what is two plus two?", T0 - 5.0);
    feed(&h, &rid0(), "done", Some(json!({"text": "four"}).to_string()));
    message(&h, "200-q2", "and three plus three?", T0 - 1.0);
    let r0 = "ph-Phase-ChatReply-200-q2";
    feed_calls(&h, r0, json!([call("c1", "examine", json!({"id": "membrane::Chat:main"})), call("c2", "examine", json!({"id": "membrane::Chat:main:message:100-q1"}))]));
    let tools = answers(&h, &format!("{r0}-t1"));
    assert_eq!(tools.len(), 2, "one answer for each call: {tools:?}");
    assert!(tools[0].contains("members = ") && tools[0].contains("message:1799999995000-r"), "the chat lists its members (the seat's reply is one; a message the person POSTs is one too): {:?}", tools[0]);
    assert!(tools[1].contains("text = what is two plus two?"), "an earlier message is read with its text: {:?}", tools[1]);
}

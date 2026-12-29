//! `chatreply` (#1143, docs/messenger.md): the chat is a peer and ships the phase `ChatReply` for its own situations: one run answers the newest message the chat has not answered; the watcher sees a message only when that run failed. The model is FAKE (fed through `LinkVal`).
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
    h.load_pack("fakeos", FAKEOS).unwrap();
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
fn message(h: &Host, id: &str, text: &str, at: f64) -> String {
    let m = format!("membrane::Chat:main:message:{id}");
    h.born(&m, "ChatMessage", props(json!({"text": text, "at": at})), "person");
    let waiting = h.get(CHAT, "waiting").as_array().cloned().unwrap_or_default();
    let mut w = waiting; w.push(json!(m));
    h.write(CHAT, "waiting", json!(w), "person");
    h.pump();
    m
}
fn run(key: &str) -> String { format!("Phase:ChatReply:{key}") }
fn rid(key: &str) -> String { format!("ph-Phase-ChatReply-{key}") }
fn shown(h: &Host, key: &str) -> String { h.get(&format!("membrane::LlmMsg:{}:0", rid(key)), "content").as_str().unwrap_or("").to_string() }
fn answer(h: &Host, key: &str, text: &str) { feed(h, &rid(key), "done", Some(json!({"text": text}).to_string())); }
fn queue(h: &Host) -> Vec<String> { h.get("Mind:main", "queue").as_array().map(|a| a.iter().map(|x| x.as_str().unwrap().to_string()).collect()).unwrap_or_default() }

#[test]
fn a_message_is_asked_once_through_chatreply_with_one_slot_and_the_watcher_is_not_asked() {
    let (h, _c) = world(Some("claude"));
    message(&h, "100-q1", "what is two plus two?", T0 - 1.0);
    assert!(h.exists(&format!("membrane::LlmRequest:{}", rid("100-q1"))), "the chat's own phase asks the model");
    let s = shown(&h, "100-q1");
    assert!(s.starts_with("PHASE chatreply"), "{s}");
    assert!(s.contains("what is two plus two?") && s.contains("text (text)"), "the page has the message and its slot: {s}");
    assert!(s.contains("phase (object)") && s.contains("expect (text)") && s.contains("within (number)"), "the watcher's own slots, one source: {s}");
    assert!(s.contains("chat") && s.contains("[phases: ChatReply]"), "the peers line: {s}");
    assert!(s.contains("at = 1799999999"), "the time of the message, the since of a later report: {s}");
    assert_eq!(h.get("Mind:main", "open"), J::Null, "the watcher is not asked about a message the chat's phase has in hand");
    assert!(queue(&h).is_empty(), "no case: {:?}", queue(&h));
}

/// the page is the message and its time (operator, 12-28: "I DID NOT DECIDE TO INSERT HISTORY INTO THE PAGE"): no earlier turn, no `recent`
#[test]
fn the_page_carries_the_message_and_its_time_and_no_earlier_turn() {
    let (h, _c) = world(Some("claude"));
    let mut facts = Map::new(); facts.insert("seat_name".into(), json!("Memo"));   // the launcher's fact
    cliffvm::host::boot_started(&h, &facts, true);
    h.pump();
    message(&h, "100-q1", "what is two plus two?", T0 - 5.0);
    answer(&h, "100-q1", "four");
    message(&h, "200-q2", "and three plus three?", T0 - 1.0);
    let s = shown(&h, "200-q2");
    assert!(s.contains("message = and three plus three?") && s.contains("at = "), "the message and its time: {s}");
    assert!(!s.contains("recent"), "no history line on the page: {s}");
    assert!(!s.contains("what is two plus two?") && !s.contains("four"), "no earlier turn on the page: {s}");
    assert!(!s.contains("Memo:") && !s.contains("reactor:") && !s.contains("person:"), "no speaker lines on the page: {s}");
}

#[test]
fn the_answer_is_the_reply_named_from_the_message_and_the_chat_has_nothing_unanswered() {
    let (h, _c) = world(Some("claude"));
    message(&h, "100-q1", "what is two plus two?", T0 - 1.0);
    answer(&h, "100-q1", "four");
    let m = "membrane::Chat:main:message:1799999999000-r";
    assert!(h.exists(m), "the reply landed: {:?}", h.get(CHAT, "refused"));
    assert_eq!(h.get(m, "text"), json!("four"));
    assert_eq!(h.get(CHAT, "unanswered"), J::Null, "answered");
    assert!(h.get(CHAT, "refused") == J::Null, "nothing refused: {:?}", h.get(CHAT, "refused"));
}

#[test]
fn a_message_that_comes_while_a_run_is_out_is_answered_by_the_next_run() {
    let (h, c) = world(Some("claude"));
    message(&h, "100-q1", "one?", T0 - 1.0);
    at_time(&c, T0 + 5.0);
    message(&h, "200-q2", "two?", T0 + 4.0);
    answer(&h, "100-q1", "late answer to one");
    assert!(h.get(CHAT, "refused") == J::Null, "a late answer is not a refusal: {:?}", h.get(CHAT, "refused"));
    assert!(h.exists(&format!("membrane::LlmRequest:{}", rid("200-q2"))), "the newer message has its own run");
    answer(&h, "200-q2", "answer to two");
    assert_eq!(h.get(CHAT, "unanswered"), J::Null, "both answered");
    assert_eq!(h.get("membrane::Chat:main:message:1800000004000-r", "text"), json!("answer to two"));
}

#[test]
fn a_run_that_fails_makes_the_message_a_case_of_the_watcher() {
    let (h, _c) = world(Some("claude"));
    message(&h, "100-q1", "boop?", T0 - 1.0);
    assert!(queue(&h).is_empty());
    feed(&h, &rid("100-q1"), "error", None);
    assert!(h.get(&run("100-q1"), "err") != J::Null, "the run failed: {:?}", h.get(&run("100-q1"), "state"));
    assert_eq!(queue(&h), vec!["Case:m-100-q1"], "the watcher sees the message after the chat's own phase failed");
}

#[test]
fn a_model_that_raises_makes_the_message_a_case_of_the_watcher() {
    let (h, _c) = world(Some("claude"));
    message(&h, "100-q1", "boop?", T0 - 1.0);
    feed(&h, &rid("100-q1"), "done", Some(json!({"error": "I cannot"}).to_string()));
    assert_eq!(queue(&h), vec!["Case:e-Phase-ChatReply-100-q1-could", "Case:m-100-q1"], "the run is an error case and the message is a case");
}

/// the chat peer's own pack says which phase it ships, at boot (an erased store loses nothing): the page of the default watcher then names it (`mind_1143`)
#[test]
fn the_chat_peer_names_the_phase_its_pack_ships() {
    let (h, _c) = world(Some("claude"));
    cliffvm::host::boot_started(&h, &Map::new(), true);   // the seat started: the packs' Boot.started setters run
    h.pump();
    assert_eq!(h.get("Peer:chat", "phases"), json!(["ChatReply"]));
}

/// a stand-in for the os peer: the class a process is, and a getter so the model's class may import the pack
const FAKEOS: &str = "PACK fakeos 1\nPROP Proc.cmd: text\nPROP Proc.out: text\nProc.ran getter: this.out != None\n";
/// what the model writes for "what is the uptime?": a class that runs a process and tells the person its output
const UPTIME: &str = "class Uptime(Phase):\n    @property\n    def situations(self):\n        return [{'key': 'u', 'args': {}}] if self.factory == True else []\n\n    @property\n    def start(self):\n        return self.factory != True\n\n    @on_set('start')\n    def run_it(self):\n        if self.start == True:\n            Proc('Proc:u', cmd='uptime')\n\n    @property\n    def said(self):\n        return entity('Proc:u').out if self.factory != True else None\n\n    @on_set('said')\n    def speak(self):\n        if self.said != None:\n            entity('membrane::Chat:main').report = {'text': self.said, 'since': entity('membrane::Chat:main').newest_unanswered['at']}\n";
fn answer_raw(h: &Host, key: &str, cs: Vec<(&str, J)>) {
    let obj: Map<String, J> = cs.into_iter().map(|(n, v)| (n.to_string(), v)).collect();
    feed(h, &rid(key), "done", Some(J::Object(obj).to_string()));
}

#[test]
fn a_chat_run_answers_with_a_class_through_the_watchers_own_slots_and_the_message_stays_open() {
    let (h, _c) = world(Some("claude"));
    message(&h, "100-q1", "what is the uptime?", T0 - 1.0);
    answer_raw(&h, "100-q1", vec![("phase", json!({"class": "Uptime", "text": UPTIME})), ("expect", json!("True")), ("within", json!(60))]);
    assert!(h.get("Pack:Uptime", "text").as_str().unwrap_or("").starts_with("PACK Uptime 1\n"), "the seat wrote the pack: {:?} {:?}", h.get("Pack:Uptime", "text"), h.get("Made:Uptime", "problem"));
    assert_eq!(h.get("Phase:Uptime", "factory"), json!(true));
    assert_eq!(h.get("Made:Uptime", "klass"), json!("Uptime"));
    assert_eq!(h.get("Prediction:u", "klass").is_null() && h.get("Prediction:100-q1", "klass").is_null(), false, "the class carries its prediction");
    assert!(h.get(CHAT, "unanswered") != J::Null, "no words yet: the message waits for the class");
    assert!(queue(&h).is_empty(), "the watcher is not asked: {:?}", queue(&h));
}

#[test]
fn the_class_runs_a_process_and_its_result_is_the_reply_to_the_person() {
    let (h, _c) = world(Some("claude"));
    message(&h, "100-q1", "what is the uptime?", T0 - 1.0);
    answer_raw(&h, "100-q1", vec![("phase", json!({"class": "Uptime", "text": UPTIME})), ("expect", json!("True")), ("within", json!(60))]);
    assert_eq!(h.get("Proc:u", "cmd"), json!("uptime"), "the class made its process");
    h.write("Proc:u", "out", json!("up 3 days"), "person");   // the (fake) os answers
    h.pump();
    assert!(h.get(CHAT, "refused") == J::Null, "{:?}", h.get(CHAT, "refused"));
    assert_eq!(h.get("membrane::Chat:main:message:1799999999000-r", "text"), json!("up 3 days"));
    assert_eq!(h.get(CHAT, "unanswered"), J::Null, "answered");
}

#[test]
fn a_refused_class_text_is_told_like_the_watchers_and_the_message_is_a_case_of_the_watcher() {
    let (h, _c) = world(Some("claude"));
    message(&h, "100-q1", "what is the uptime?", T0 - 1.0);
    answer_raw(&h, "100-q1", vec![("phase", json!({"class": "Bad", "text": "class Bad(Phase):\n    @property\n    def situations(self):\n        return list([])\n"})), ("expect", json!("True")), ("within", json!(60))]);
    assert!(!h.exists("Pack:Bad"), "nothing loaded");
    assert!(h.get("Made:Bad", "problem").is_string(), "the refusal is told: {:?}", h.get("Made:Bad", "problem"));
    assert_eq!(queue(&h), vec!["Case:m-100-q1"], "the watcher sees the message: its chat run produced no words and no class");
}

#[test]
fn a_run_that_answers_neither_text_nor_a_class_fails_like_any_other() {
    let (h, _c) = world(Some("claude"));
    message(&h, "100-q1", "hm?", T0 - 1.0);
    answer_raw(&h, "100-q1", vec![("expect", json!("True"))]);
    assert_eq!(queue(&h), vec!["Case:m-100-q1"]);
}

#[test]
fn a_class_without_its_prediction_loads_by_the_watchers_rule() {
    let (h, _c) = world(Some("claude"));
    message(&h, "100-q1", "what is the uptime?", T0 - 1.0);
    answer_raw(&h, "100-q1", vec![("phase", json!({"class": "Uptime", "text": UPTIME}))]);
    assert!(h.exists("Pack:Uptime"), "no prediction is no problem: the class is loaded");
    assert_eq!(h.get("Made:Uptime", "problem"), serde_json::Value::Null, "{:?}", h.get("Made:Uptime", "problem"));
}

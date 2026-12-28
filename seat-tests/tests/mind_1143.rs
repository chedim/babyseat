//! `mind` (#1143, docs/mind.md): a model woken only by CASES (a failed property, a failed Future, a refused write, a person's unanswered message) that edits the graph with `define`,
//! `remove` and `say`. The model is FAKE: its replies are fed through `LinkVal` the way `reactor_ask_1143.rs` does it; no inference runs. The clock is a fake one (nothing sleeps).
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
fn go(h: &Host, c: &Time, t: f64) { at_time(c, t); h.tick(); h.pump(); }
const T0: f64 = 1_800_000_000.0;
const CHAT: &str = "membrane::Chat:main";

/// a seat of the packs the slice reads and writes, started the real way (the root of trust grants the packs that need it), with a chat that has a model (`server`) or none
fn world(server: Option<&str>) -> (Host, Time) {
    let c: Time = Arc::new(AtomicU64::new(T0.to_bits()));
    let cc = c.clone();
    let store = std::env::temp_dir().join(format!("mind-{}-{}.sqlite3", std::process::id(), common::unique()));
    let mut o = Options::new(Some(store.to_string_lossy().to_string()));
    o.effects = true;
    o.clock = Box::new(move || f64::from_bits(cc.load(Ordering::SeqCst)));
    let h = Host::open(o).unwrap();
    h.load_app(&repo().join("membrane/packs/boot.c1f"), true).unwrap();
    for n in ["entity", "fs", "edit", "fetch", "sql", "store", "door", "door_tools", "semtext", "mentions", "router", "chat", "llm", "cron", "time", "peer", "llm_peer", "phase", "mind"] {
        h.load_pack(n, &pack(n)).unwrap_or_else(|e| panic!("pack {n}: {e}"));
    }
    // a pack of a class the model may fix: `Box.price` fails while `n` is 0
    h.load_pack("shop", "PACK shop 1\nPROP Lamp.power: number\nBox.price getter: 100 / this.n\nBox.other getter: 7\n").unwrap();
    h.load_pack("mood", "PACK mood 1\n").unwrap();   // the face reads the mood by name only here: a stub keeps the vector and embedding packs out of this test
    h.load_pack("face", &pack("face")).unwrap_or_else(|e| panic!("pack face: {e}"));
    h.rebuild();
    let mut chat = props(json!({"name": "main"}));
    if let Some(s) = server { chat.insert("server".into(), json!(s)); chat.insert("settings".into(), json!({"max_new": 7})); }
    h.born(CHAT, "Chat", chat, "person");
    h.pump();
    cliffvm::host::boot_started(&h, &Map::new(), true);
    h.pump();
    (h, c)
}
fn feed(h: &Host, rid: &str, state: &str, finish: &str, text: &str, calls: Option<J>) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!(state)); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!(finish));
    if state == "error" { reply.insert("error".into(), json!("it broke")); }
    if let Some(c) = calls { reply.insert("tool_calls".into(), c); }
    h.feed_val(&format!("claude::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.pump();
    h.feed_val(&format!("claude::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": text}))), 1.0);
    h.pump();
}
/// the fake model answers with these calls: [(name, arguments)]
fn answer(h: &Host, rid: &str, cs: Vec<(&str, J)>) {
    let calls: Vec<J> = cs.into_iter().map(|(n, a)| json!({"name": n, "arguments": a})).collect();
    feed(h, rid, "done", "tool_calls", "", Some(J::Array(calls)));
}
fn prose(h: &Host, rid: &str, text: &str) { feed(h, rid, "done", "stop", text, None); }
fn failing_box(h: &Host, id: &str) { h.born(id, "Box", props(json!({"n": 0})), "person"); h.pump(); }
fn req(n: u32) -> String { format!("membrane::LlmRequest:mind-{n}") }
/// what the model was shown: the system text and the case
fn system(h: &Host, n: u32) -> String { h.get(&format!("membrane::LlmMsg:mind-{n}:s"), "content").as_str().unwrap_or("").to_string() }
fn shown(h: &Host, n: u32) -> String { h.get(&format!("membrane::LlmMsg:mind-{n}:0"), "content").as_str().unwrap_or("").to_string() }
fn open_of(h: &Host) -> J { h.get("Mind:main", "open") }
/// the rows of a `query` come from the store a moment later (an effect, not a getter): wait, pumping, until the ask the page leads to is out
fn waits_for_ask(h: &Host, rid: &str) { for _ in 0..200 { if open_of(h) == json!(rid) { return; } std::thread::sleep(std::time::Duration::from_millis(25)); h.pump(); } }
fn queue(h: &Host) -> Vec<String> { h.get("Mind:main", "queue").as_array().map(|a| a.iter().map(|x| x.as_str().unwrap().to_string()).collect()).unwrap_or_default() }
fn first_class(h: &Host, id: &str) -> String { h.get(id, "parents").as_array().and_then(|a| a.iter().map(|x| x.as_str().unwrap().to_string()).find(|c| c != "cls:error")).unwrap_or_default() }
const FIXED: &str = "Fixed.price getter:\n  WHEN this.n == 0: 0\n  ELSE: super.price\n";

#[test]
fn a_failing_property_opens_a_case_and_wakes_the_model_with_the_case_and_nothing_else() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    assert_eq!(queue(&h), vec!["Case:e-Box-1-price"], "one case, named by its kind, target and property");
    assert_eq!(h.get("Case:e-Box-1-price", "kind"), json!("error"));
    assert_eq!(h.get("Case:e-Box-1-price", "target"), json!("Box:1"));
    assert_eq!(h.get("Case:e-Box-1-price", "open"), json!(true));
    assert_eq!(open_of(&h), json!("mind-1"), "one request is out");
    assert_eq!(h.get(&req(1), "server"), json!("claude"));
    assert_eq!(h.get(&req(1), "settings"), json!({"max_new": 7}), "the chat's settings go on the request");
    let tools: Vec<String> = h.get(&req(1), "tools").as_array().unwrap().iter().map(|t| h.get(t.as_str().unwrap(), "spec")["function"]["name"].as_str().unwrap().to_string()).collect();
    assert_eq!(tools, vec!["define", "remove", "say", "query", "read", "write", "run"], "exactly these tools");
    assert_eq!(h.get(&req(1), "messages").as_array().unwrap().len(), 2, "the system text and the case: no history");
    let s = shown(&h, 1);
    for want in ["Box:1", "price", "division by zero", "100 / this.n", "cls:box"] { assert!(s.contains(want), "the case shows {want}: {s}"); }
    assert!(!s.contains("Case:") || s.contains("e-Box-1-price"), "it names its own case only: {s}");
    let sys = system(&h, 1);
    for bad in ["history", "earlier", "previous conversation", "no memory", "cannot remember"] { assert!(!sys.to_lowercase().contains(bad), "the system text never mentions {bad}: {sys}"); }
    for tool in ["define", "remove", "say", "query", "read", "write", "run"] { assert!(sys.contains(tool), "the system text names {tool}"); }
    assert_eq!(h.get("Mind:main", "sent").as_object().map(|o| o.len()), None, "nothing is recorded as shown before an answer");
}

#[test]
fn a_define_of_a_subclass_that_fixes_the_property_closes_the_case() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, "mind-1", vec![("define", json!({"class": "Fixed", "text": FIXED, "adopt": ["Box:1"]}))]);
    assert_eq!(h.get("Box:1", "price"), json!(0), "the adopted instance reads the new class first");
    assert_eq!(first_class(&h, "Box:1"), "cls:fixed");
    assert_eq!(h.get("Case:e-Box-1-price", "open"), json!(false), "its target stopped failing");
    assert!(queue(&h).is_empty());
    assert_eq!(h.get("Made:Fixed", "text"), json!(FIXED));
    assert_eq!(h.get("Made:Fixed", "adopters"), json!(["Box:1"]));
    assert_eq!(h.get("Made:Fixed", "case"), json!("Case:e-Box-1-price"));
    assert_eq!(h.get("Pack:Fixed", "privileged"), J::Null, "the pack of the model's class is not privileged");
    assert_eq!(open_of(&h), J::Null, "nothing more is asked: no case is open");
    h.born("Box:2", "Box", props(json!({"n": 5})), "person");
    h.pump();
    assert_eq!(h.get("Box:2", "price"), json!(20.0), "an instance that did not adopt is the base class, as before");
}

#[test]
fn a_refused_define_comes_back_with_the_engines_reason_and_the_old_class_keeps_running() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    // a class that is well formed and does not fix the case: it is asked about again with what came of the define
    answer(&h, "mind-1", vec![("define", json!({"class": "Half", "text": "Half.other getter: 8\n", "adopt": ["Box:1"]}))]);
    assert_eq!(h.get("Box:1", "other"), json!(8));
    assert_eq!(open_of(&h), json!("mind-2"), "the case is still open and now shows what was done");
    assert!(shown(&h, 2).contains("Half"), "the case shows the class the model made: {}", shown(&h, 2));
    answer(&h, "mind-2", vec![("define", json!({"class": "Half", "text": "Half.other getter: ((\n"}))]);
    assert_eq!(h.get("Box:1", "other"), json!(8), "the old class keeps running");
    assert_eq!(open_of(&h), json!("mind-3"));
    let s = shown(&h, 3);
    assert!(s.contains("refused") && s.contains("not an expression"), "the engine's reason comes back to the model: {s}");
    assert_eq!(h.get("Made:Half", "text"), json!("Half.other getter: 8\n"), "the class's text is the one that runs");
}

#[test]
fn a_model_class_cannot_take_the_name_of_a_base_pack_nor_define_another_class() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, "mind-1", vec![("define", json!({"class": "time", "text": "Future.at getter: 1\n"})), ("define", json!({"class": "Shopper", "text": "Box.price getter: 3\n"})), ("define", json!({"class": "Peer", "text": "Peer.x getter: 1\n"}))]);
    for c in ["time", "Shopper", "Peer"] { assert!(!h.exists(&format!("Made:{c}")), "{c} was made: it was refused"); }
    assert_eq!(h.get("Pack:time", "text"), J::Null, "the base pack time was not replaced");
    assert!(h.get("Box:1", "failed").is_object(), "the base class is exactly as before");
    let s = shown(&h, 2);
    assert!(s.contains("time") && s.contains("a pack of the seat"), "the reason names the pack: {s}");
    assert!(s.contains("Shopper") && s.contains("another class"), "a line that defines another class is refused: {s}");
    assert!(s.contains("Peer") && s.contains("a pack of the seat"), "the name is compared without case: {s}");
}

#[test]
fn adopt_switches_an_instance_and_remove_switches_it_back_and_leaves_a_tombstone() {
    let (h, c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, "mind-1", vec![("define", json!({"class": "Half", "text": "Half.other getter: 8\n", "adopt": ["Box:1"]}))]);
    assert_eq!(first_class(&h, "Box:1"), "cls:half");
    go(&h, &c, T0 + 5.0);
    answer(&h, "mind-2", vec![("remove", json!({"class": "Half"}))]);
    assert_eq!(first_class(&h, "Box:1"), "cls:box", "the base is exactly as before");
    assert_eq!(h.get("Box:1", "other"), json!(7));
    assert!(!h.exists("Made:Half") || h.get("Made:Half", "text") == J::Null, "the class is gone");
    let tomb = "Tomb:Half-".to_string() + &format!("{}", ((T0 + 5.0) * 1000.0) as u64);
    assert!(h.exists(&tomb), "{tomb}");
    assert_eq!(h.get(&tomb, "text"), json!("Half.other getter: 8\n"));
    assert_eq!(h.get(&tomb, "adopters"), json!(["Box:1"]));
    assert_eq!(h.get(&tomb, "case"), json!("Case:e-Box-1-price"), "the case in flight when it was removed");
    assert_eq!(h.get(&tomb, "at"), json!(T0 + 5.0));
    assert_eq!(h.get("Pack:Half", "text"), json!(""), "the pack is removed");
    // a class that is not the model's cannot be removed
    answer(&h, "mind-3", vec![("remove", json!({"class": "Box"}))]);
    assert!(h.get("Box:1", "failed").is_object());
    assert!(shown(&h, 4).contains("not a class you made"), "{}", shown(&h, 4));
}

#[test]
fn a_persons_unanswered_message_wakes_the_model_and_say_answers_it() {
    let (h, _c) = world(Some("claude"));
    let m = "membrane::Chat:main:message:100-q1";
    h.born(m, "ChatMessage", props(json!({"text": "what is the price of box one?", "at": T0 - 1.0, "speaker": "person"})), "person");
    h.write(CHAT, "waiting", json!([m]), "person");
    h.pump();
    assert_eq!(queue(&h), vec!["Case:m-100-q1"]);
    assert_eq!(h.get("Case:m-100-q1", "kind"), json!("message"));
    assert_eq!(open_of(&h), json!("mind-1"));
    assert!(shown(&h, 1).contains("what is the price of box one?"), "{}", shown(&h, 1));
    answer(&h, "mind-1", vec![("say", json!({"text": "It is 12."}))]);
    assert_eq!(h.get(CHAT, "unanswered"), J::Null, "the chat counts the message answered");
    assert_eq!(h.get("Case:m-100-q1", "open"), json!(false));
    let said: Vec<J> = h.get(CHAT, "members").as_array().cloned().unwrap_or_default();
    assert_eq!(said.len(), 1, "one reply is attached to the chat");
    assert_eq!(h.get(said[0].as_str().unwrap(), "text"), json!("It is 12."));
    assert_eq!(h.get(said[0].as_str().unwrap(), "sent_by"), json!("reactor"));
    assert_eq!(open_of(&h), J::Null);
}

#[test]
fn a_failed_future_opens_a_case_with_its_reason_and_its_write() {
    let (h, _c) = world(Some("claude"));
    h.born("Lamp:1", "Lamp", props(json!({"power": 1})), "person");
    h.born("Future:f1", "Future", props(json!({"offset": "4s", "after": T0 - 100.0, "do": {"entity": "Lamp:1", "prop": "power", "value": 1}, "missed": T0 - 50.0})), "person");
    h.pump();
    assert_eq!(h.get("Future:f1", "state"), json!("failed"));
    assert_eq!(queue(&h), vec!["Case:f-Future-f1"]);
    assert_eq!(h.get("Case:f-Future-f1", "kind"), json!("future"));
    let s = shown(&h, 1);
    assert!(s.contains("Future:f1") && s.contains("its time passed while the seat was down") && s.contains("Lamp:1"), "the case shows the Future, its reason and its write: {s}");
    assert!(s.contains("Lamp:1") && h.get("Case:f-Future-f1", "neighbours").to_string().contains("Lamp:1"), "the entity the write names is a neighbour");
}

#[test]
fn a_refused_write_opens_a_case_when_the_sweep_next_runs() {
    let (h, c) = world(Some("claude"));
    h.born("Lamp:1", "Lamp", props(json!({"power": 1})), "person");
    h.pump();
    h.write("Lamp:1", "power", json!("text"), "person");
    h.pump();
    assert!(h.get("Lamp:1", "refused").is_string(), "the receipt is there");
    go(&h, &c, T0 + 61.0);
    assert_eq!(queue(&h), vec!["Case:r-Lamp-1"]);
    assert_eq!(h.get("Case:r-Lamp-1", "kind"), json!("refused"));
    assert!(shown(&h, 1).contains("was refused"), "{}", shown(&h, 1));
}

#[test]
fn with_no_server_nothing_wakes_and_the_case_waits_for_one() {
    let (h, _c) = world(None);
    failing_box(&h, "Box:1");
    assert_eq!(queue(&h), vec!["Case:e-Box-1-price"], "the case is opened all the same");
    assert_eq!(open_of(&h), J::Null);
    assert!(!h.exists(&req(1)), "no request is written");
    assert!(h.get("Mind:main", "note").as_str().unwrap().contains("no model"), "it says why: {}", h.get("Mind:main", "note"));
    h.write(CHAT, "server", json!("claude"), "person");
    h.pump();
    assert_eq!(open_of(&h), json!("mind-1"), "the model is asked once the chat has one");
}

#[test]
fn one_request_is_in_flight_at_a_time_and_the_next_case_waits_for_the_answer() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    failing_box(&h, "Box:2");
    assert_eq!(queue(&h).len(), 2);
    assert_eq!(open_of(&h), json!("mind-1"));
    assert!(shown(&h, 1).contains("Box:1") && !shown(&h, 1).contains("Box:2"), "the oldest case alone: {}", shown(&h, 1));
    assert!(!h.exists(&req(2)));
    h.pump();
    assert!(!h.exists(&req(2)), "nothing more is asked while a request is open");
    prose(&h, "mind-1", "I looked.");
    assert_eq!(open_of(&h), json!("mind-2"));
    assert!(shown(&h, 2).contains("Box:2") && !shown(&h, 2).contains("Box:1"), "the next case: {}", shown(&h, 2));
    assert!(!h.exists(&req(1)), "the answered request is retired");
}

#[test]
fn a_case_that_did_not_change_is_not_asked_twice() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    prose(&h, "mind-1", "nothing to change");
    assert_eq!(open_of(&h), J::Null, "the same case shows the same view: it is not asked again");
    assert!(!h.exists(&req(2)));
    assert_eq!(queue(&h), vec!["Case:e-Box-1-price"], "it stays open: only its target closes it");
}

#[test]
fn an_error_answer_is_asked_again_later_and_the_wait_is_told() {
    let (h, c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    feed(&h, "mind-1", "error", "error", "", None);
    assert_eq!(h.get("Mind:main", "fails"), json!(1));
    assert_eq!(open_of(&h), J::Null, "not at once");
    assert!(h.get("Mind:main", "note").as_str().unwrap().contains("it broke"), "{}", h.get("Mind:main", "note"));
    go(&h, &c, T0 + 0.5);
    assert_eq!(open_of(&h), J::Null);
    go(&h, &c, T0 + 2.0);
    assert_eq!(open_of(&h), json!("mind-2"), "asked again after the pause");
    prose(&h, "mind-2", "ok");
    assert_eq!(h.get("Mind:main", "fails"), json!(0), "an answer ends the run of failures");
}

/// the request of an open ask can disappear (Memo's first start on the new packs: the start-up sweep of `llm_peer` retired it, 12-27): then the ask is not open any more, the model is asked again with a new request, and nothing waits for an answer that cannot come
#[test]
fn an_ask_whose_request_is_gone_is_not_open_and_the_model_is_asked_again() {
    let (h, c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    assert_eq!(open_of(&h), json!("mind-1"));
    h.write(&req(1), "retire", json!(true), "person");
    h.pump(); go(&h, &c, T0 + 2.0);
    assert!(h.get(&req(1), "server").is_null(), "the request is gone");
    assert_eq!(open_of(&h), json!("mind-2"), "the ask is made again with a new request");
    assert_eq!(h.get(&req(2), "server"), json!("claude"));
    answer(&h, "mind-2", vec![("define", json!({"class": "Fixed", "text": "Fixed.price getter: 5", "adopt": ["Box:1"]}))]);
    assert_eq!(open_of(&h), J::Null, "the answer closes the ask");
}

/// a case the model keeps failing must not hold the others back (Memo, 12-27: a small model repeated one refused define seventeen times, and a message from the person would have waited behind it): the case asked fewest times goes first, and among equals the oldest
#[test]
fn a_case_never_asked_goes_before_a_case_that_was_asked_and_stays_open() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, "mind-1", vec![("define", json!({"class": "Half", "text": "Half.other getter: 8\n", "adopt": ["Box:1"]}))]);
    assert_eq!(open_of(&h), json!("mind-2"), "alone, the open case is asked again with what came of the define");
    answer(&h, "mind-2", vec![("define", json!({"class": "Half", "text": "Half.other getter: ((\n"}))]);
    assert_eq!(open_of(&h), json!("mind-3"));
    let m = "membrane::Chat:main:message:100-q1";
    h.born(m, "ChatMessage", props(json!({"text": "are you there?", "at": T0 - 1.0, "speaker": "person"})), "person");
    h.write(CHAT, "waiting", json!([m]), "person");
    h.pump();
    answer(&h, "mind-3", vec![("define", json!({"class": "Half", "text": "Half.other getter: ((\n"}))]);
    assert_eq!(open_of(&h), json!("mind-4"));
    assert!(shown(&h, 4).contains("are you there?"), "the message is asked before the case that was asked three times: {}", shown(&h, 4));
}

/// `say` answers a message and nothing else (Memo, 12-27: asked about a failing property, the model used `say` to tell of its failure, and that text became the answer to the person's unanswered message): outside a message case it is refused with its reason, nothing reaches the chat, and the message stays unanswered
#[test]
fn say_outside_a_message_case_is_refused_and_reaches_no_one() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    let m = "membrane::Chat:main:message:100-q1";
    h.born(m, "ChatMessage", props(json!({"text": "are you there?", "at": T0 - 1.0, "speaker": "person"})), "person");
    h.write(CHAT, "waiting", json!([m]), "person");
    h.pump();
    assert!(shown(&h, 1).contains("Box:1"), "the ask is about the failing property: {}", shown(&h, 1));
    answer(&h, "mind-1", vec![("say", json!({"text": "I could not fix the box."}))]);
    assert_eq!(h.get(CHAT, "members").as_array().map(|a| a.len()).unwrap_or(0), 0, "nothing was said to the person");
    assert!(h.get(CHAT, "unanswered").as_array().map(|a| a.len()).unwrap_or(0) == 1, "the message is still unanswered: {:?}", h.get(CHAT, "unanswered"));
    assert!(h.get("Call:mind-1-0", "problem").as_str().unwrap_or("").contains("message"), "the model is told why: {:?}", h.get("Call:mind-1-0", "problem"));
}

/// the chat and the page order messages by id, and an id starts with its time in milliseconds (the person's `<ms>-…`, the reactor's `<ms>-r<n>`): a reply of `mind` that was named by the request (`mind-103-…`) sorted after every message of the person, so the person's newest message stood ABOVE the answer before it and the page did not clear the older exchange (Memo, 12-27)
#[test]
fn a_reply_of_the_mind_is_named_by_the_time_of_its_ask_so_it_orders_between_the_messages() {
    let (h, c) = world(Some("claude"));
    let m1 = "membrane::Chat:main:message:1799999990000-q1";
    h.born(m1, "ChatMessage", props(json!({"text": "first?", "at": 1_799_999_990.0, "speaker": "person"})), "person");
    h.write(CHAT, "waiting", json!([m1]), "person");
    at_time(&c, 1_800_000_010.0);
    h.pump();
    answer(&h, "mind-1", vec![("say", json!({"text": "one."}))]);
    let said: Vec<String> = h.get(CHAT, "members").as_array().cloned().unwrap_or_default().iter().map(|x| x.as_str().unwrap().to_string()).collect();
    assert_eq!(said.len(), 1, "one reply: {said:?}");
    let id = said[0].rsplit(":message:").next().unwrap().to_string();
    let ms: u64 = id.split('-').next().unwrap().parse().unwrap_or_else(|_| panic!("the reply's id starts with its time in milliseconds: {id}"));
    assert!(ms > 1_799_999_990_000 && ms <= 1_800_000_010_000, "after the message it answers, not after the clock: {id}");
    assert!(id.as_str() < "1800000020000-q2", "the reply sorts before the person's next message: {id}");
}

/// a message case shows the message and what is needed to answer it, never the messages it is linked to (`prev`, `next`): through them the model read its own earlier replies and the questions they answered, and answered the old question again with every new reply (Memo, 12-27)
#[test]
fn a_message_case_does_not_show_the_neighbouring_messages_of_the_chat() {
    let (h, _c) = world(Some("claude"));
    let old = "membrane::Chat:main:message:1799999900000-q0";
    let rep = "membrane::Chat:main:message:1799999910000-mind-0";
    let new = "membrane::Chat:main:message:1799999990000-q1";
    h.born(old, "ChatMessage", props(json!({"text": "how are you doing", "at": 1_799_999_900.0, "speaker": "person", "next": rep})), "person");
    h.born(rep, "ChatMessage", props(json!({"text": "Fine, thank you.", "at": 1_799_999_910.0, "speaker": "reactor", "prev": old, "next": new})), "person");
    h.born(new, "ChatMessage", props(json!({"text": "what is the price of box one?", "at": 1_799_999_990.0, "speaker": "person", "prev": rep})), "person");
    h.write(CHAT, "waiting", json!([new]), "person");
    h.pump();
    let s = shown(&h, 1);
    assert!(s.contains("what is the price of box one?"), "the message itself is shown: {s}");
    for bad in ["how are you doing", "Fine, thank you.", "1799999900000-q0", "1799999910000-mind-0"] { assert!(!s.contains(bad), "the case does not show {bad}: {s}"); }
}

/// the four tools of the door's field ops, under shorter names (docs/mind.md, "query, read, write, run"): what a call did is a line of the NEXT ask of the case, whole
#[test]
fn query_lists_the_entities_of_a_kind_and_the_next_ask_shows_every_row() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    h.born("Box:2", "Box", props(json!({"n": 1})), "person");
    h.born("Box:3", "Box", props(json!({"n": 2})), "person");
    h.pump();
    answer(&h, "mind-1", vec![("query", json!({"q": "kind:Box"}))]);
    waits_for_ask(&h, "mind-2");
    assert_eq!(open_of(&h), json!("mind-2"), "the case is still open and the model is asked again");
    let s = shown(&h, 2);
    for want in ["query", "Box:1 (Box)", "Box:2 (Box)", "Box:3 (Box)"] { assert!(s.contains(want), "the page shows {want}: {s}"); }
    answer(&h, "mind-2", vec![("query", json!({"q": "name~:Box:2"}))]);
    waits_for_ask(&h, "mind-3");
    let s = shown(&h, 3);
    assert!(s.contains("Box:2 (Box)") && !s.contains("name~:Box:2: Box:1"), "a name prefix narrows the rows: {s}");
    answer(&h, "mind-3", vec![("query", json!({"q": "kind:Box", "count": true}))]);
    waits_for_ask(&h, "mind-4");
    assert!(shown(&h, 4).contains("3 entity(ies)"), "count says how many: {}", shown(&h, 4));
}

#[test]
fn read_shows_the_index_of_an_entity_in_the_next_ask() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, "mind-1", vec![("read", json!({"spec": "Box:1"}))]);
    let s = shown(&h, 2);
    for want in ["read Box:1", "price", "other"] { assert!(s.contains(want), "the page shows {want}: {s}"); }
}

#[test]
fn write_sets_a_property_and_what_reacts_to_it_runs() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, "mind-1", vec![("write", json!({"spec": "Box:1", "prop": "n", "value": 4}))]);
    assert_eq!(h.get("Box:1", "n"), json!(4));
    assert_eq!(h.get("Box:1", "price"), json!(25.0), "the getter reads the new value");
    assert_eq!(open_of(&h), J::Null, "the case closed: the property does not fail now");
}

#[test]
fn write_to_the_text_of_a_pack_is_refused_with_its_reason_and_the_pack_is_as_it_was() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    let before = h.get("Pack:shop", "text");
    answer(&h, "mind-1", vec![("write", json!({"spec": "Pack:shop", "prop": "text", "value": "PACK shop 1\nBox.price getter: 1\n"}))]);
    assert_eq!(h.get("Pack:shop", "text"), before, "the pack is as it was");
    assert_eq!(h.get("Box:1", "other"), json!(7));
    let p = h.get("Call:mind-1-0", "problem");
    assert!(p.as_str().unwrap_or("").contains("pack") && p.as_str().unwrap_or("").contains("define"), "the model is told why and what to do: {p:?}");
    answer(&h, "mind-2", vec![("write", json!({"spec": "membrane::Pack:shop", "prop": "text", "value": "PACK shop 1\nBox.price getter: 1\n"}))]);
    assert_eq!(h.get("Pack:shop", "text"), before, "the namespaced spelling is refused too");
    assert!(h.get("Call:mind-2-0", "problem").as_str().unwrap_or("").contains("pack"));
}

#[test]
fn run_runs_a_block_of_c1f_and_the_next_ask_shows_its_value_and_a_failed_block_its_reason() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, "mind-1", vec![("run", json!({"code": "20 + 22"}))]);
    assert!(shown(&h, 2).contains("run") && shown(&h, 2).contains("42"), "the value of the block: {}", shown(&h, 2));
    answer(&h, "mind-2", vec![("run", json!({"code": "('Box:1').n = 5"}))]);
    assert_eq!(h.get("Box:1", "n"), json!(5), "a block writes");
    assert_eq!(open_of(&h), J::Null, "and the case closed");
    h.write("Box:1", "n", json!(0), "person");
    h.pump();
    let n = h.get("Mind:main", "n").as_u64().unwrap();
    answer(&h, &format!("mind-{n}"), vec![("run", json!({"code": "((("}))]);
    let s = shown(&h, (n + 1) as u32);
    assert!(s.contains("run") && s.contains("not an expression"), "a block that does not parse comes back with the engine's reason: {s}");
}

/// among cases asked equally often a person's message goes first: the person is waiting, and cases that nobody can act on pile up (Memo, 12-27: fifty never-asked refused writes stood in front of the newest message)
#[test]
fn among_cases_asked_equally_often_a_message_goes_before_the_older_cases() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    assert_eq!(open_of(&h), json!("mind-1"), "the first case is asked and its request is out");
    failing_box(&h, "Box:2");
    let m = "membrane::Chat:main:message:100-q1";
    h.born(m, "ChatMessage", props(json!({"text": "are you there?", "at": T0 - 1.0, "speaker": "person"})), "person");
    h.write(CHAT, "waiting", json!([m]), "person");
    h.pump();
    answer(&h, "mind-1", vec![("define", json!({"class": "Half", "text": "Half.other getter: 8\n", "adopt": ["Box:1"]}))]);
    assert_eq!(open_of(&h), json!("mind-2"));
    assert!(shown(&h, 2).contains("are you there?"), "the message is asked before Box:2, which is older and was not asked either: {}", shown(&h, 2));
}


/// the model finds how a thing is done in the graph's own help (`Help:<topic>` entities, `Help:index` lists them) and reads a topic with `run`: the system text says so and names the two topics that cover what a person asks most (a program, a file) (Memo, 12-27: asked to run `uname -a` it answered in words that it cannot, and never looked)
#[test]
fn the_system_text_points_at_the_help_entities_and_says_how_to_read_one() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    let sys = system(&h, 1);
    for want in ["Help:index", "Help:os", "Help:files", "[text]"] { assert!(sys.contains(want), "the system text names {want}: {sys}"); }
}

/// a restart loses the request that was out (the peer's reply died with the seat): the stored `Mind:main` keeps its counters, so it waited for that request for ever and Memo stood silent for every message after the restart (12-27: "the graph should be restart-tolerant"): at the start an ask that was out counts as finished, and the case is asked again
#[test]
fn an_ask_that_was_out_when_the_seat_restarted_is_given_up_and_the_case_is_asked_again() {
    let (h, c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    assert_eq!(open_of(&h), json!("mind-1"), "an ask is out");
    at_time(&c, T0 + 5.0);   // the request is still stored, its reply is gone with the seat

    cliffvm::host::boot_started(&h, &Map::new(), true);
    h.pump(); go(&h, &c, T0 + 6.0);
    assert_eq!(open_of(&h), json!("mind-2"), "the case is asked again with a new request after the start");
    assert_eq!(h.get("Mind:main", "n"), json!(2), "the counters are kept: the ids of the earlier asks are not used again");
}


/// the page and the consoles say "working" from `Face:main.working`: while the mind has a request out to the model the seat is working, and idle when it is answered (Memo, 12-27: "it should say working when working"; the signal knew only the reactor's open turn)
#[test]
fn the_face_says_working_while_the_mind_has_a_request_out_and_idle_after_the_answer() {
    let (h, _c) = world(Some("claude"));
    assert_eq!(h.get("Face:main", "working"), json!(false), "nothing is asked: idle");
    failing_box(&h, "Box:1");
    assert_eq!(open_of(&h), json!("mind-1"));
    assert_eq!(h.get("Face:main", "working"), json!(true), "a request is out to the model: working");
    answer(&h, "mind-1", vec![("define", json!({"class": "Fixed", "text": "Fixed.price getter: 5", "adopt": ["Box:1"]}))]);
    assert_eq!(h.get("Face:main", "working"), json!(false), "answered and nothing else open: idle");
}

/// the chat's model is changed while an ask is out (Memo, 12-27: the first ask went to the 4B that was off, the chat was then moved to Haiku, and the dead request stayed "out" for ever): the ask that was out to the old model is given up and the case is asked again of the new one; no timer
#[test]
fn an_ask_out_to_a_model_the_chat_no_longer_uses_is_given_up_and_asked_again_of_the_new_one() {
    let (h, c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    assert_eq!(open_of(&h), json!("mind-1"));
    assert_eq!(h.get(&req(1), "server"), json!("claude"));
    h.write(CHAT, "server", json!("other"), "person");
    h.pump(); go(&h, &c, T0 + 2.0);
    assert_eq!(open_of(&h), json!("mind-2"), "the case is asked again");
    assert_eq!(h.get(&req(2), "server"), json!("other"), "of the model the chat has now");
}

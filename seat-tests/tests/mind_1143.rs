//! `mind` (#1143, docs/mind.md, docs/phase.md): the CASES (a failed property, a failed Future, a refused write, a person's unanswered message) are the pile; the DEFAULT WATCHER, one phase, shows the pile to the
//! model, which writes phases (the slot `phase`) and answers people (the slot `reply`). No tools. The model is FAKE: its replies are fed through `LinkVal` the way `reactor_ask_1143.rs` does it; no inference runs. The clock is a fake one (nothing sleeps).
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
    for n in ["entity", "fs", "edit", "fetch", "sql", "store", "door", "door_tools", "semtext", "mentions", "router", "chat", "llm", "cron", "time", "peer", "llm_peer", "phase", "link", "reactor", "mind"] {
        h.load_pack(n, &pack(n)).unwrap_or_else(|e| panic!("pack {n}: {e}"));
    }
    // a pack of a class the model may fix: `Box.price` fails while `n` is 0
    h.load_pack("shop", "PACK shop 1\nPROP Lamp.power: number\nPROP Box.n: number\nBox.price getter: 100 / this.n\nBox.other getter: 7\n").unwrap();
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
/// the fake model returns the values of the slots, one JSON object: [(slot, value)]
fn answer_raw(h: &Host, rid: &str, cs: Vec<(&str, J)>) {
    let obj: Map<String, J> = cs.into_iter().map(|(n, v)| (n.to_string(), v)).collect();
    feed(h, rid, "done", Some(J::Object(obj).to_string()));
}
/// an answer that defines a class carries its prediction (docs/mind.md, "Predictions"): the helper gives one that holds, for the tests that are about something else
fn answer(h: &Host, rid: &str, mut cs: Vec<(&str, J)>) {
    if cs.iter().any(|(n, _)| *n == "phase") && !cs.iter().any(|(n, _)| *n == "expect" || *n == "within") {
        cs.push(("expect", json!("True")));
        cs.push(("within", json!(3600)));
    }
    answer_raw(h, rid, cs)
}
/// the c1f the transpiler makes of the model's Python (what the seat loads behind its own header)
fn c1f_of(py: &str) -> String { cliffvm::pyc1f::python_to_c1f(py, &Default::default()).unwrap_or_else(|d| panic!("{}", d.iter().map(cliffvm::pyc1f::render).collect::<Vec<_>>().join(" | "))).c1f }
fn failing_box(h: &Host, id: &str) { h.born(id, "Box", props(json!({"n": 0})), "person"); h.pump(); }
/// the request id of the n-th invocation of the default watcher
fn rid(n: u32) -> String { format!("ph-Phase-Default-w{n}") }
fn req(n: u32) -> String { format!("membrane::LlmRequest:{}", rid(n)) }
fn system(h: &Host, n: u32) -> String { h.get(&format!("membrane::LlmMsg:{}:s", rid(n)), "content").as_str().unwrap_or("").to_string() }
fn shown(h: &Host, n: u32) -> String { h.get(&format!("membrane::LlmMsg:{}:0", rid(n)), "content").as_str().unwrap_or("").to_string() }
fn tool_names(h: &Host, n: u32) -> Vec<String> {
    (0..8).filter_map(|i| { let id = format!("membrane::LlmTool:{}:{i}", rid(n)); if h.exists(&id) { h.get(&id, "spec")["function"]["name"].as_str().map(|s| s.to_string()) } else { None } }).collect()
}
fn open_of(h: &Host) -> J { h.get("Mind:main", "open") }
fn queue(h: &Host) -> Vec<String> { h.get("Mind:main", "queue").as_array().map(|a| a.iter().map(|x| x.as_str().unwrap().to_string()).collect()).unwrap_or_default() }
fn message(h: &Host, id: &str, text: &str, at: f64) -> String {
    let m = format!("membrane::Chat:main:message:{id}");
    h.born(&m, "ChatMessage", props(json!({"text": text, "at": at})), "person");
    h.write(CHAT, "waiting", json!([m]), "person");
    h.pump();
    m
}
/// a phase written the way the model writes it (Python): it covers every box whose price fails, shows the count, and its slot `n` writes the count of the box
const FIXBOX: &str = "class FixBox(Phase):\n    n: float\n\n    @property\n    def situations(self):\n        return [{'key': replace(x.eid, ':', '-'), 'args': {'box': x.eid}} for x in instances('Box') if 'price' in keys(x.failed or {})] if self.factory == True else []\n\n    @property\n    def count(self):\n        return entity(self.args['box'])['n']\n\n    @on_set('n')\n    def fixbox_apply(self):\n        if self.n != None:\n            entity(self.args['box']).n = self.n\n";

/// what the page says the watcher is for: a case closes by writing its target right, a kind of case that comes back is covered by a phase (operator, 2026-12-28)
#[test]
fn the_page_of_the_default_watcher_says_a_case_closes_by_writing_its_target_right() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    let s = shown(&h, 1);
    assert!(s.contains("The pile below is what no phase covers: failed properties, failed futures, refused writes and messages from people. A case closes when its target is written right: use your tools on the target. A kind of case that comes back is covered by a phase (slot phase)."), "{s}");
    assert!(!s.contains("Close it: write a phase"), "the old purpose is gone: {s}");
}

#[test]
fn a_failing_property_opens_a_case_and_the_default_watcher_shows_the_pile_with_two_slots_and_two_field_tools() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    assert_eq!(queue(&h), vec!["Case:e-Box-1-price"]);
    assert_eq!(open_of(&h), json!(rid(1)), "one request is out");
    let s = shown(&h, 1);
    assert!(s.contains("DEFAULT") && s.contains("Box:1.failed = {\"price\": \"arithmetic: division by zero\"}"), "the pile has the state line of the case: {s}");
    assert!(!s.contains("needs you") && !s.contains("Reason:"), "no prose: {s}");
    assert!(!s.contains("other"), "nothing else of the graph is shown: {s}");
    assert_eq!(tool_names(&h, 1), vec!["examine".to_string(), "create".to_string(), "edit".to_string(), "delete".to_string()], "the watcher's request carries the four field tools (docs/phase.md); the answer is still the function's return value");
    assert!(shown(&h, 1).contains("phase (object)") && !shown(&h, 1).contains("reply"), "the only OUT slot is phase: the default watcher has no reply exit");
    let sys = system(&h, 1);
    for old in ["define(", "query(", "run(", "say(", "seven tools", "remove("] { assert!(!sys.contains(old), "{old} left in the system text: {sys}"); }
}

#[test]
fn the_slot_phase_writes_a_class_and_makes_its_factory() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, &rid(1), vec![("phase", json!({"class": "FixBox", "text": FIXBOX}))]);
    assert!(h.get("Pack:FixBox", "text").as_str().unwrap_or("").starts_with("PACK FixBox 1\n"), "the seat wrote the pack of the class: {:?}", h.get("Pack:FixBox", "text"));
    assert_eq!(h.get("Pack:FixBox", "good_text").is_string(), true, "the engine accepted it");
    assert_eq!(h.get("Phase:FixBox", "parents"), json!(["cls:fixbox", "cls:phase"]));
    assert_eq!(h.get("Phase:FixBox", "factory"), json!(true));
    assert_eq!(h.get("Phase:FixBox", "kname"), json!("FixBox"));
}

#[test]
fn a_class_text_that_carries_its_own_pack_line_is_loaded_under_the_seats_pack_line() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    // the model writes a PACK line of its own (lower case, as the pack files are named): the seat's line is the one the pack has
    let text = format!("pack('fixbox', '1')\n{FIXBOX}");
    answer(&h, &rid(1), vec![("phase", json!({"class": "FixBox", "text": text}))]);
    assert_eq!(h.get("Pack:FixBox", "good_text").is_string(), true, "the engine accepted it: {:?}", h.get("Pack:FixBox", "error"));
    assert_eq!(h.get("Pack:FixBox", "text").as_str().unwrap_or("").matches("PACK ").count(), 1, "one PACK line, the seat's");
}

#[test]
fn a_phase_the_model_wrote_takes_its_kind_and_the_pile_is_not_asked_again_about_it() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, &rid(1), vec![("phase", json!({"class": "FixBox", "text": FIXBOX}))]);
    assert_eq!(h.get("Phase:FixBox:Box-1", "state"), json!("asking"), "the new phase's factory made the invocation for the situation and it was asked");
    assert!(shown_of(&h, "ph-Phase-FixBox-Box-1").contains("count = 0"), "{}", shown_of(&h, "ph-Phase-FixBox-Box-1"));
    assert!(!h.exists(&req(2)), "the default watcher is not asked again about the same pile");
    answer(&h, "ph-Phase-FixBox-Box-1", vec![("n", json!(5))]);
    assert_eq!(h.get("Box:1", "price"), json!(20.0), "the phase fixed the box");
    assert_eq!(h.get("Case:e-Box-1-price", "open"), json!(false), "the case closed because the property stopped failing");
    assert_eq!(queue(&h), Vec::<String>::new(), "the pile is empty");
    assert!(!h.exists(&req(2)), "and nothing is asked: a kind a phase covers costs no more asks");
}
fn shown_of(h: &Host, rid: &str) -> String { h.get(&format!("membrane::LlmMsg:{rid}:0"), "content").as_str().unwrap_or("").to_string() }

#[test]
fn while_an_ask_is_out_the_pile_grows_and_the_next_ask_shows_all_of_it_with_what_is_new_marked() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    assert!(h.exists(&req(1)), "the first case is asked");
    assert!(shown(&h, 1).contains("Box:1.failed") && !shown(&h, 1).contains("Box:2"), "{}", shown(&h, 1));
    failing_box(&h, "Box:2");
    assert!(!h.exists(&req(2)), "one ask at a time: the model is busy, the pile grows");
    answer(&h, &rid(1), vec![]);
    assert!(h.exists(&req(2)), "the changed pile is asked once the answer is in");
    let s = shown(&h, 2);
    assert!(s.contains("Box:1.failed") && s.contains("Box:2.failed"), "the whole pile is one page: {s}");
    let (before, after) = s.split_once("NEW SINCE THE LAST ASK").unwrap_or_else(|| panic!("the page marks what is new: {s}"));
    assert!(after.contains("Box:2") && !after.contains("Box:1"), "only the case that came while the model was busy is under the marker: {after}");
    assert!(before.contains("Box:1"), "the old line stays in the pile: {before}");
    answer(&h, &rid(2), vec![]);
    assert!(!h.exists(&req(3)), "a pile that did not change is not asked twice");
}

#[test]
fn a_message_case_does_not_show_the_neighbouring_messages_of_the_chat() {
    let (h, _c) = world(Some("claude"));
    let m1 = "membrane::Chat:main:message:100-q1";
    let m2 = "membrane::Chat:main:message:200-q2";
    h.born(m1, "ChatMessage", props(json!({"text": "how are you doing", "at": T0 - 20.0, "next": m2})), "person");
    h.born(m2, "ChatMessage", props(json!({"text": "boop", "at": T0 - 1.0, "prev": m1})), "person");
    h.write(CHAT, "waiting", json!([m2]), "person");
    h.pump();
    let s = shown(&h, 1);
    assert!(s.contains("boop"), "{s}");
    assert!(!s.contains("how are you doing"), "the older message is not shown through `prev`: {s}");
}

#[test]
fn a_failed_future_opens_a_case_with_its_reason_and_its_write() {
    let (h, _c) = world(Some("claude"));
    h.born("Lamp:1", "Lamp", props(json!({"power": 1})), "person");
    h.born("Future:f1", "Future", props(json!({"offset": "4s", "after": T0 - 100.0, "do": {"entity": "Lamp:1", "prop": "power", "value": 1}, "missed": T0 - 50.0})), "person");
    h.pump();
    assert_eq!(h.get("Future:f1", "state"), json!("failed"));
    assert_eq!(queue(&h), vec!["Case:f-Future-f1"]);
    let s = shown(&h, 1);
    assert!(s.contains("Future:f1") && s.contains("its time passed while the seat was down") && s.contains("Lamp:1"), "the pile shows the Future, its reason and its write: {s}");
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
    assert!(shown(&h, 1).contains("was refused"), "{}", shown(&h, 1));
}

#[test]
fn with_no_server_nothing_wakes_and_the_pile_waits_for_one() {
    let (h, _c) = world(None);
    failing_box(&h, "Box:1");
    assert_eq!(queue(&h), vec!["Case:e-Box-1-price"], "the case is opened all the same");
    assert_eq!(open_of(&h), J::Null);
    assert!(!h.exists(&req(1)), "no request is written");
    assert!(h.get("Mind:main", "note").as_str().unwrap().contains("no model"), "it says why: {}", h.get("Mind:main", "note"));
    h.write(CHAT, "server", json!("claude"), "person");
    h.pump();
    assert_eq!(open_of(&h), json!(rid(1)), "the model is asked once the chat has one");
}

#[test]
fn an_error_answer_is_asked_again_later_and_the_wait_is_told() {
    let (h, c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    feed(&h, &rid(1), "error", None);
    assert_eq!(open_of(&h), J::Null);
    assert!(h.get("Mind:main", "note").as_str().unwrap().contains("it broke"), "{}", h.get("Mind:main", "note"));
    assert!(!h.exists(&req(2)), "not asked again at once");
    go(&h, &c, T0 + 2.0);
    assert_eq!(open_of(&h), json!(rid(2)), "asked again once the wait is over");
}

#[test]
fn an_ask_that_was_out_when_the_seat_restarted_is_given_up_and_the_pile_is_asked_again() {
    let (h, c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    assert_eq!(open_of(&h), json!(rid(1)));
    h.write(&req(1), "retire", json!(true), "person");   // its reply died with the seat
    go(&h, &c, T0 + 5.0);
    assert_eq!(open_of(&h), json!(rid(2)), "the pile is asked again with a new request");
}

#[test]
fn an_ask_out_to_a_model_the_chat_no_longer_uses_is_given_up_and_asked_again_of_the_new_one() {
    let (h, c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    assert_eq!(h.get(&req(1), "server"), json!("claude"));
    h.write(CHAT, "server", json!("other"), "person");
    go(&h, &c, T0 + 2.0);
    assert_eq!(open_of(&h), json!(rid(2)), "the case is asked again");
    assert_eq!(h.get(&req(2), "server"), json!("other"), "of the model the chat has now");
}

#[test]
fn the_face_says_working_while_a_request_is_out_to_the_model_and_idle_after_the_answer() {
    let (h, _c) = world(Some("claude"));
    assert_eq!(h.get("Face:main", "working"), json!(false), "nothing is asked: idle");
    failing_box(&h, "Box:1");
    assert_eq!(open_of(&h), json!(rid(1)));
    assert_eq!(h.get("Face:main", "working"), json!(true), "a request is out to the model: working");
    answer(&h, &rid(1), vec![]);
    assert_eq!(h.get("Face:main", "working"), json!(false), "answered and nothing else open: idle");
}

#[test]
fn a_phase_other_than_the_default_watcher_also_makes_the_face_say_working() {
    let (h, _c) = world(Some("claude"));
    h.load_pack("fixbox", &format!("PACK fixbox 1\nIMPORT phase\nIMPORT shop\n{}", c1f_of(FIXBOX))).unwrap();
    h.rebuild();
    failing_box(&h, "Box:1");
    h.born("Phase:FixBox", "Phase", props(json!({"factory": true, "kname": "FixBox"})), "person");
    h.write("Phase:FixBox", "parents", json!(["cls:fixbox", "cls:phase"]), "person");
    h.pump();
    assert_eq!(h.get("Phase:FixBox:Box-1", "state"), json!("asking"));
    assert_eq!(h.get("Face:main", "working"), json!(true));
}




/// the peers are the index of what the graph offers: `Peer:<name>` has a `purpose` and a `help`; the page of the default watcher lists every peer, always (operator, 12-27: "use Peer entities as beacons")
#[test]
fn the_page_of_the_default_watcher_lists_every_peer() {
    let (h, _c) = world(Some("claude"));
    h.born("Peer:os", "Peer", props(json!({"purpose": "runs commands: write a Process with argv"})), "person");
    h.born("Peer:quiet", "Peer", props(json!({})), "person");
    h.pump();
    failing_box(&h, "Box:1");
    let page = shown(&h, 1);
    assert!(page.contains("PEERS"), "the page has the peers: {page}");
    assert!(page.contains("os: runs commands: write a Process with argv"), "{page}");
    assert!(page.lines().any(|l| l == "quiet [up]"), "a peer with no purpose is listed by its name: {page}");
}


/// a peer that ships phases names them on its line of the page: `Peer.phases` (operator, 12-28: "link the Peer entities to peer-provided stages using a Peer entity field so that the model knows about those stages")
#[test]
fn a_peer_that_ships_phases_names_them_on_its_line_of_the_page() {
    let (h, _c) = world(Some("claude"));
    h.born("Peer:os", "Peer", props(json!({"purpose": "runs commands", "phases": ["RunCheck", "RunFix"]})), "person");
    h.born("Peer:bare", "Peer", props(json!({"phases": ["Solo"]})), "person");
    h.born("Peer:plain", "Peer", props(json!({"purpose": "says hello"})), "person");
    h.pump();
    failing_box(&h, "Box:1");
    let page = shown(&h, 1);
    assert!(page.contains("os: runs commands [phases: RunCheck, RunFix]"), "{page}");
    assert!(page.lines().any(|l| l == "bare [phases: Solo] [up]"), "a peer with no purpose and phases: {page}");
    assert!(page.lines().any(|l| l == "plain: says hello [up]"), "a peer with none has only the state: {page}");
}

/// the peer's line ends with the id of its help entity, so the model reads it with `examine` (operator, 12-28: "ok" to the `help:` token); a peer with none keeps its line
#[test]
fn a_peer_with_a_help_entity_ends_its_line_with_its_id() {
    let (h, _c) = world(Some("claude"));
    h.born("Peer:os", "Peer", props(json!({"purpose": "runs commands", "phases": ["RunFix"], "help": "os::About:main"})), "person");
    h.born("Peer:fs", "Peer", props(json!({"purpose": "files", "help": "fs::About:main"})), "person");
    h.born("Peer:bare", "Peer", props(json!({"help": "bare::About:main"})), "person");
    h.born("Peer:plain", "Peer", props(json!({"purpose": "says hello", "phases": ["Solo"]})), "person");
    h.pump();
    failing_box(&h, "Box:1");
    let page = shown(&h, 1);
    assert!(page.lines().any(|l| l == "os: runs commands [phases: RunFix] help: os::About:main [up]"), "{page}");
    assert!(page.lines().any(|l| l == "fs: files help: fs::About:main [up]"), "{page}");
    assert!(page.lines().any(|l| l == "bare help: bare::About:main [up]"), "a peer with no purpose: {page}");
    assert!(page.lines().any(|l| l == "plain: says hello [phases: Solo] [up]"), "a peer with no help keeps its line: {page}");
}

/// every peer says its link state on the page (operator, 12-28: "go"): its line ends with ` [up]` or ` [down]`
#[test]
fn every_peer_ends_its_line_with_up_or_down() {
    let (h, _c) = world(Some("claude"));
    h.born("Vm:os", "Vm", props(json!({"kind": "peer", "link": "gone"})), "person");
    h.born("Vm:fs", "Vm", props(json!({"kind": "peer", "link": "up"})), "person");
    h.born("Peer:os", "Peer", props(json!({"purpose": "runs commands", "phases": ["RunFix"], "help": "os::About:main", "entry": "Entry:os"})), "person");
    h.born("Peer:fs", "Peer", props(json!({"purpose": "files", "entry": "Entry:fs"})), "person");
    h.born("Peer:plain", "Peer", props(json!({"purpose": "says hello"})), "person");
    h.pump();
    failing_box(&h, "Box:1");
    let page = shown(&h, 1);
    assert!(page.lines().any(|l| l == "os: runs commands [phases: RunFix] help: os::About:main [down]"), "{page}");
    assert!(page.lines().any(|l| l == "fs: files [up]"), "a peer that is up says so: {page}");
    assert!(page.lines().any(|l| l == "plain: says hello [up]"), "a peer with no link entry counts as up: {page}");
}

/// the default watcher has no reply exit (operator, 12-27): a person's message is in the pile, and an answer that names `reply` writes nothing to the chat
#[test]
fn a_persons_message_is_in_the_pile_and_the_default_watcher_has_no_reply_exit() {
    let (h, _c) = world(Some("claude"));
    message(&h, "100-q1", "what is the price of box one?", T0 - 1.0);
    assert_eq!(queue(&h), vec!["Case:m-100-q1"]);
    assert!(shown(&h, 1).contains("what is the price of box one?"), "{}", shown(&h, 1));
    assert!(!shown(&h, 1).contains("reply"), "the page offers no reply: {}", shown(&h, 1));
    answer(&h, &rid(1), vec![("reply", json!("It is 12."))]);
    assert!(h.get(CHAT, "unanswered") != J::Null, "no exit answered the message: it is still unanswered");
    assert!(h.get(CHAT, "members").as_array().map(|a| a.is_empty()).unwrap_or(true), "nothing was written to the chat");
}

/// the page fits the model (operator, 12-28): with a limit on the peer, a long case and a long pile are cut to their shares, each keeps its kind and target; with none, nothing is cut
#[test]
fn the_page_of_the_default_watcher_fits_the_limit_of_the_model() {
    let (h, _c) = world(Some("claude"));
    h.born("Peer:claude", "Peer", props(json!({"context": 800})), "person");   // 3200 characters
    h.pump();
    message(&h, "100-q1", &"x".repeat(20000), T0 - 1.0);
    for i in 1..6 { failing_box(&h, &format!("Box:{i}")); }
    answer(&h, &rid(1), vec![]);
    let page = shown(&h, 2);
    assert!(!page.is_empty(), "the pile is asked again");
    assert!(page.len() <= 3200, "the page ({} characters) is within the model's limit: {}", page.len(), &page[..400.min(page.len())]);
    assert!(page.contains("...") && page.contains("Box:5"), "a long line is cut and every case stays in the pile: {page}");
}

#[test]
fn a_peer_with_no_limit_gets_the_page_whole() {
    let (h, _c) = world(Some("claude"));
    let long = "y".repeat(5000);
    message(&h, "100-q1", &long, T0 - 1.0);
    assert!(shown(&h, 1).contains(&long) && !shown(&h, 1).contains("..."));
}




/// the text of a class the model wrote is readable from a getter of another class it writes (`Pack:<Class>.text`, the exact class name): the model builds its own examine (operator, 12-28)
#[test]
fn a_class_the_model_writes_can_read_the_text_of_another_class_it_wrote() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    failing_box(&h, "Box:2");
    answer(&h, &rid(1), vec![("phase", json!({"class": "FixBox", "text": FIXBOX}))]);
    h.pump();
    let peek = "class Peek(Phase):\n    @property\n    def src(self):\n        return str(entity('Pack:FixBox')['text'])\n";
    answer(&h, &rid(2), vec![("phase", json!({"class": "Peek", "text": peek}))]);
    h.born("Peek:1", "Peek", props(json!({})), "person");
    h.pump();
    let src = h.get("Peek:1", "src");
    assert!(src.as_str().unwrap_or("").contains("FixBox.n"), "the getter reads the text of the other class: {src:?}");
}

#[test]
fn zz_time_long_reasons() {
    let (h, _c) = world(Some("claude"));
    let words: String = (0..400).map(|i| format!("Thing:{i}.x ")).collect();
    h.load_pack("tt", &format!("PACK tt 1\nIMPORT shop 1\nPROP Box.junk: text\nBox.boom getter: error('{}')\n", words.trim())).unwrap();
    h.rebuild();
    let t0 = std::time::Instant::now();
    for i in 0..20 { failing_box(&h, &format!("Box:{i}")); }
    eprintln!("TIME 20 cases with long reasons {:?}", t0.elapsed());
    let t1 = std::time::Instant::now();
    let _ = h.get("Case:e-Box-1-price", "ids");
    eprintln!("TIME ids {:?} queue {}", t1.elapsed(), queue(&h).len());
}

/// a class the model mends and the engine refuses again shows the engine's reason in the MADE line, not "a later phase replaced this text" (operator, 12-28)
#[test]
fn a_mended_class_the_engine_refuses_shows_the_reason_in_its_line() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    failing_box(&h, "Box:2");
    failing_box(&h, "Box:3");
    let good = "class Bad(Phase):\n    reply: str\n\n    @property\n    def situations(self):\n        return []\n\n    @property\n    def shown(self):\n        return self.reply\n";
    let bad = BAD;
    answer(&h, &rid(1), vec![("phase", json!({"class": "Bad", "text": good}))]);
    answer(&h, &rid(2), vec![("phase", json!({"class": "Bad", "text": bad}))]);
    let lines = h.get("Phase:default", "made_lines");
    let line = lines.as_array().unwrap().iter().filter_map(|l| l.as_str()).find(|l| l.contains("Bad")).unwrap_or_else(|| panic!("{lines:?}")).to_string();
    assert!(line.contains("Pack:Bad.error = ") && line.contains("declared twice") && line.contains("class Bad(Phase):"), "the line is the class as written and the engine's reason as a write: {line}");
}

/// the model's own `{"error": why}` to the default watcher closes that ask: the reason stays on the run, and it is no new case of the pile (operator, 12-28: the watcher made junk by answering "I can't" and being asked again about its own answer)
#[test]
fn the_default_watchers_own_error_answer_makes_no_case_and_no_new_ask() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    let before = queue(&h);
    answer(&h, &rid(1), vec![("error", json!("this is not mine to fix"))]);
    assert_eq!(h.get("Phase:Default:w1", "raised"), json!("this is not mine to fix"), "the reason stays on the run");
    assert_eq!(queue(&h), before, "the pile did not grow a case for the error: {:?}", queue(&h));
    assert!(!h.exists(&req(2)), "the same pile is not asked again about its own refusal");
}

/// a class the engine refuses changes what the model is shown (its line says the reason), so the pile is asked again; without it the watcher sat silent with a refused class and an unchanged pile
#[test]
fn a_class_the_engine_refuses_is_asked_again_with_its_reason() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    let bad = BAD;
    answer(&h, &rid(1), vec![("phase", json!({"class": "Bad", "text": bad}))]);
    let key = format!("x-Bad-{}", (h.get("Made:Bad", "at").as_f64().unwrap() * 1000.0) as i64);
    answer(&h, &teach_rid(&key), vec![("lesson", json!("a property is declared once"))]);
    assert!(h.exists(&req(2)), "the refusal is news: the pile is asked again");
    assert!(shown(&h, 2).contains("declared twice"), "and the page says why: {}", shown(&h, 2));
}

/// the model answers the SAME class name again, and the text is refused for another reason: the class's line carries the NEW reason and the pile is asked again (live 12-28: the first refusal stayed on `Made:<class>` for ever, the later answers were refused in silence and the watcher sat idle with the message unanswered)
#[test]
fn a_class_answered_again_with_another_refusal_shows_the_new_reason_and_is_asked_again() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    let a = "class Bad(Phase):\n    @property\n    def situations(self):\n        return list([])\n";
    let b = "class Bad(Phase):\n    @property\n    def situations(self):\n        return [].order_by('x')\n";
    answer(&h, &rid(1), vec![("phase", json!({"class": "Bad", "text": a}))]);
    let key = format!("x-Bad-{}", (h.get("Made:Bad", "at").as_f64().unwrap() * 1000.0) as i64);
    answer(&h, &teach_rid(&key), vec![("lesson", json!("a list is written with brackets"))]);
    assert!(h.exists(&req(2)), "the first refusal asks again");
    answer(&h, &rid(2), vec![("phase", json!({"class": "Bad", "text": b}))]);
    let problem = h.get("Made:Bad", "problem").to_string();
    assert!(problem.contains("order_by"), "the class's refusal is the latest one: {problem}");
    let key2 = format!("x-Bad-{}", (h.get("Made:Bad", "at").as_f64().unwrap() * 1000.0) as i64);
    answer(&h, &teach_rid(&key2), vec![("lesson", json!("a method is a function"))]);
    assert!(h.exists(&req(3)), "the new refusal is news: the pile is asked a third time");
    assert!(shown(&h, 3).contains("order_by"), "and the page says why: {}", shown(&h, 3));
}

/// the model is told who it is and what it is (operator, 12-28: the prompt "that was telling Memo who it is and what it is"): the system text of every phase says so; the reactor's text went with the reactor
#[test]
fn the_launch_fact_seat_name_is_the_name_the_system_text_gives_the_model() {
    let (h, _c) = world(Some("claude"));
    let mut facts = serde_json::Map::new(); facts.insert("seat_name".into(), json!("Memo"));   // the launcher's fact
    cliffvm::host::boot_started(&h, &facts, true);
    h.pump();
    failing_box(&h, "Box:1");
    let s = system(&h, 1);
    assert!(s.starts_with("You are Memo, a self-programmable semantic graph with automatic recall."), "the seat's name leads: {s}");
}

#[test]
fn the_system_text_of_a_phase_tells_the_model_who_it_is_and_what_it_is() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    let s = system(&h, 1);
    assert!(s.starts_with("You are a self-programmable semantic graph with automatic recall. Every computer system attached to you is a peer"), "no name is set: {s}");
    assert!(s.contains("the files, the processes, the chat, the clock are entities you can read and manipulate to perform actions on those systems"), "{s}");
    assert!(s.contains("A peer's own page says what its entities mean."), "{s}");
    assert!(s.contains("IN is what you see, OUT is what you set."), "the step's own rules stay: {s}");
    assert!(!s.contains("self-modifying") && !s.contains("one step of that graph") && !s.contains("stages"), "nothing of the old text or the reactor's stages: {s}");
}

/// a phase that carries the four graph tools (the default watcher) says so; Teach carries none and does not
#[test]
fn the_system_text_names_the_four_tools_only_for_a_phase_that_has_them() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    let tools = "Your tools are `examine`, `create`, `edit` and `delete`, and they work on any entity.";
    let d = system(&h, 1);
    answer(&h, &rid(1), vec![("phase", json!({"class": "Hold", "text": HOLD}))]);
    assert!(d.contains(tools) && d.ends_with("If you cannot do the step, answer {\"error\": \"why\"}."), "the default watcher names its tools: {d}");
    let t = h.get(&format!("membrane::LlmMsg:{}:s", teach_rid("e-Phase-Hold-done")), "content").as_str().unwrap_or("").to_string();
    assert!(t.starts_with("You are a self-programmable semantic graph with automatic recall."), "Teach has the same opening: {t}");
    assert!(!t.contains("Your tools are") && !t.contains("examine"), "Teach has no tools and does not say so: {t}");
    assert!(t.ends_with("If you cannot do the step, answer {\"error\": \"why\"}."), "{t}");
}

/// a class of the model's whose `done` is an Error until its `reply` is written (what the seat showed as "it does not fail now" while the property did fail)
/// a class the transpiler takes and the engine refuses: its property is declared twice (line 3 of the Python)
const BAD: &str = "class Bad(Phase):\n    reply: str\n    reply: str\n\n    @property\n    def shown(self):\n        return self.reply\n";

const WAITS: &str = "PROP Waits.reply: text\nWaits.done getter: True if this.reply != None else Error('no reply yet')\n";

#[test]
fn a_case_of_a_waiting_getter_is_open_and_says_what_the_entity_holds() {
    let (h, _c) = world(Some("claude"));
    h.load_pack("waits", &format!("PACK waits 1\n{WAITS}")).unwrap();
    h.rebuild();
    h.born("Waits:1", "Waits", props(json!({})), "person");
    h.pump();
    assert_eq!(h.get("Waits:1", "failed"), json!({"done": "no reply yet"}), "the entity fails");
    assert_eq!(h.get("Case:e-Waits-1-done", "fails"), json!({"done": "no reply yet"}), "the case reads what its target holds");
    assert_eq!(h.get("Case:e-Waits-1-done", "open"), json!(true));
    assert_eq!(queue(&h), vec!["Case:e-Waits-1-done"]);
    h.write("Waits:1", "reply", json!("hi"), "person");
    h.pump();
    assert_eq!(h.get("Case:e-Waits-1-done", "open"), json!(false), "the case closes when the property stops failing");
    assert!(queue(&h).is_empty());
    h.write("Waits:1", "reply", json!(null), "person");
    h.pump();
    assert_eq!(h.get("Waits:1", "failed"), json!({"done": "no reply yet"}), "it fails again");
    assert_eq!(h.get("Case:e-Waits-1-done", "open"), json!(true), "and the same case is open again: it read what its target holds now");
    assert_eq!(queue(&h), vec!["Case:e-Waits-1-done"]);
}

/// the live shape: a class the model wrote through the slot `phase`, whose factory has a `done` that is an Error until a reply is written
const HOLD: &str = "class Hold(Phase):\n    reply: str\n\n    @property\n    def situations(self):\n        return []\n\n    @property\n    def done(self):\n        return True if self.reply != None else Error('no reply yet')\n";

#[test]
fn the_case_of_a_class_the_model_wrote_reads_what_its_factory_holds() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, &rid(1), vec![("phase", json!({"class": "Hold", "text": HOLD}))]);
    h.pump();
    let f = h.get("Phase:Hold", "failed");
    assert_eq!(f, json!({"done": "no reply yet"}), "the factory fails: {f}");
    assert_eq!(h.get("Case:e-Phase-Hold-done", "fails"), f, "the case reads the same");
    assert_eq!(h.get("Case:e-Phase-Hold-done", "open"), json!(true));
    assert!(!h.get("Case:e-Phase-Hold-done", "reason").as_str().unwrap_or("").contains("does not fail now"));
}

/// THE CASE AS SOURCE (docs/mind.md; operator 12-28: "cases in cliffhanger code", no prose, no comments)
#[test]
fn a_message_case_is_the_constructor_line_of_the_message_and_has_no_reason() {
    let (h, _c) = world(Some("claude"));
    message(&h, "200-q2", "boop? \"q\"", T0 - 1.0);
    assert_eq!(h.get("Case:m-200-q2", "view"), json!("membrane::Chat:main:message:200-q2 = ChatMessage(at: 1799999999.0, text: \"boop? \\\"q\\\"\")"));
    assert_eq!(h.get("Case:m-200-q2", "reason"), json!(""), "a message is not a reason");
}

#[test]
fn a_failing_case_is_the_state_line_and_the_text_of_the_pack_when_it_is_the_models_own() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    assert_eq!(h.get("Case:e-Box-1-price", "view"), json!("Box:1.failed = {\"price\": \"arithmetic: division by zero\"}"), "a class of the seat: the state line only");
    answer(&h, &rid(1), vec![("phase", json!({"class": "Hold", "text": HOLD}))]);
    let v = h.get("Case:e-Phase-Hold-done", "view").as_str().unwrap_or("").to_string();
    assert!(v.starts_with("class Hold(Phase):") && v.contains("def done(self):") && v.contains("Error('no reply yet')"), "the class the model wrote, shown as Python: {v}");
    assert!(!v.contains("PACK ") && !v.contains("IMPORT ") && !v.contains("pack(") && !v.contains("requires("), "none of the lines the seat wrote: {v}");
    assert!(v.ends_with("Phase:Hold.failed = {\"done\": \"no reply yet\"}"), "{v}");
    assert!(!v.contains("Defined by") && !v.contains("Classes of") && !v.contains("Near it") && !v.contains("Reason:"), "{v}");
}

#[test]
fn a_refused_case_is_the_constructor_line_and_the_refusal_as_a_write_line() {
    let (h, c) = world(Some("claude"));
    h.born("Lamp:1", "Lamp", props(json!({"power": 1})), "person");
    h.pump();
    h.write("Lamp:1", "power", json!("text"), "person");
    h.pump();
    go(&h, &c, T0 + 61.0);
    assert_eq!(h.get("Case:r-Lamp-1", "view"), json!("Lamp:1 = Lamp(power: 1)\nLamp:1.refused = \"Lamp:1.power is a number: \\\"text\\\" was refused\""));
}

// ---- what a case teaches (docs/mind.md): the model's own failed cases go through one `Teach` call before the watcher ----------------------------

fn teach_rid(key: &str) -> String { format!("ph-Phase-Teach-{key}") }

/// a class the model wrote (`Hold`) whose `done` fails: its case is the model's own, so it is taught before it is shown to the watcher
fn holding(h: &Host) {
    failing_box(h, "Box:1");
    answer(h, &rid(1), vec![("phase", json!({"class": "Hold", "text": HOLD}))]);
}

#[test]
fn a_case_of_a_class_the_model_made_is_taught_before_the_watcher_sees_it() {
    let (h, _c) = world(Some("claude"));
    holding(&h);
    assert_eq!(h.get("Case:e-Phase-Hold-done", "open"), json!(true));
    assert!(!queue(&h).contains(&"Case:e-Phase-Hold-done".to_string()), "not shown to the watcher yet: {:?}", queue(&h));
    let page = h.get(&format!("membrane::LlmMsg:{}:0", teach_rid("e-Phase-Hold-done")), "content").as_str().unwrap_or("").to_string();
    assert_eq!(page.lines().next(), Some("PHASE teach"), "the Teach phase is asked: {page}");
    assert!(page.contains("Phase:Hold.failed = {\"done\": \"no reply yet\"}") && page.contains("lesson (text)"), "the page is the case as source and the one slot: {page}");
    answer(&h, &teach_rid("e-Phase-Hold-done"), vec![("lesson", json!("a done that is an Error until the reply exists is a failure"))]);
    assert_eq!(h.get("Lesson:e-Phase-Hold-done", "text"), json!("a done that is an Error until the reply exists is a failure"), "the lesson is a SemText");
    assert!(queue(&h).contains(&"Case:e-Phase-Hold-done".to_string()), "now the watcher sees the case: {:?}", queue(&h));
}

#[test]
fn a_teach_call_that_fails_does_not_hold_the_case_back() {
    let (h, _c) = world(Some("claude"));
    holding(&h);
    answer(&h, &teach_rid("e-Phase-Hold-done"), vec![("error", json!("no lesson from me"))]);
    assert!(queue(&h).contains(&"Case:e-Phase-Hold-done".to_string()), "{:?}", queue(&h));
    assert!(h.get("Lesson:e-Phase-Hold-done", "text").is_null(), "no lesson was made");
    assert!(!queue(&h).iter().any(|c| c.contains("Teach")), "the refusal of the Teach call makes no case: {:?}", queue(&h));
}

#[test]
fn an_error_of_a_class_of_the_seat_is_not_taught() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    assert_eq!(queue(&h), vec!["Case:e-Box-1-price"]);
    assert!(!h.exists(&format!("membrane::LlmRequest:{}", teach_rid("e-Box-1-price"))), "no Teach call for a class the model did not make");
}

/// a class the engine refused is the model's own mistake: it is taught before the watcher is asked about it again (its page is the class as written and the reason as a write line)
#[test]
fn a_class_the_engine_refuses_is_taught_before_the_pile_is_asked_again() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    let bad = BAD;
    answer(&h, &rid(1), vec![("phase", json!({"class": "Bad", "text": bad}))]);
    let made = h.get("Made:Bad", "at").as_f64().unwrap();
    let key = format!("x-Bad-{}", (made * 1000.0) as i64);
    let page = h.get(&format!("membrane::LlmMsg:{}:0", teach_rid(&key)), "content").as_str().unwrap_or("").to_string();
    assert_eq!(page.lines().next(), Some("PHASE teach"), "the refusal is taught: {page}");
    assert!(page.contains("class Bad(Phase):") && page.contains("Pack:Bad.error = \"") && page.contains("declared twice") && !page.contains("PACK Bad 1"), "the class as written, then the reason: {page}");
    assert!(!h.exists(&req(2)), "the pile is not asked again before the lesson");
    answer(&h, &teach_rid(&key), vec![("lesson", json!("a property is declared once"))]);
    assert_eq!(h.get(&format!("Lesson:{key}"), "text"), json!("a property is declared once"));
    assert!(h.exists(&req(2)), "now the refusal is news");
    assert!(shown(&h, 2).contains("declared twice"), "{}", shown(&h, 2));
}

/// a class the model made is no refused case (live, 12-28: every `Made` carries `refused` as a getter, so 66 classes opened 66 cases that nothing could close and each asked the watcher again): its refusal is taught and kept on `Made`; a write refused on any other entity is still a case
#[test]
fn a_class_the_model_made_is_no_refused_case_but_a_refused_write_of_another_entity_is() {
    let (h, c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    let bad = BAD;
    answer(&h, &rid(1), vec![("phase", json!({"class": "Bad", "text": bad}))]);
    assert_eq!(h.get("Made:Bad", "refused"), json!(true), "the refusal is kept on Made");
    let made = h.get("Made:Bad", "at").as_f64().unwrap();
    let key = format!("x-Bad-{}", (made * 1000.0) as i64);
    assert!(h.exists(&format!("membrane::LlmRequest:{}", teach_rid(&key))), "the refusal is still taught");
    h.born("Lamp:1", "Lamp", props(json!({"power": 1})), "person");
    h.pump();
    h.write("Lamp:1", "power", json!("text"), "person");
    h.pump();
    go(&h, &c, T0 + 61.0);
    let q = queue(&h);
    assert!(q.contains(&"Case:r-Lamp-1".to_string()), "a refused write of another entity is a case: {q:?}");
    assert!(!h.exists("Case:r-Made-Bad"), "a class the model made is no case: {q:?}");
    assert!(q.iter().all(|k| !k.starts_with("Case:r-Made")), "{q:?}");
}

/// a class that LOADED is no refused case either (its `refused` getter reads false, and false is not nothing)
#[test]
fn a_class_that_loaded_is_no_refused_case() {
    let (h, c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    let good = "class Good(Phase):\n    note: str\n\n    @property\n    def situations(self):\n        return []\n\n    @on_set('note')\n    def keep(self, value):\n        entity('Box:1').n = len(value)\n";
    answer(&h, &rid(1), vec![("phase", json!({"class": "Good", "text": good})), ("expect", json!("entity('Box:1').n == 0")), ("within", json!(30))]);
    go(&h, &c, T0 + 61.0);
    assert!(h.exists("Made:Good"), "the class is made");
    assert!(queue(&h).iter().all(|k| !k.starts_with("Case:r-Made")), "{:?}", queue(&h));
}

/// a Teach call that fails does not hold a refused class back either
#[test]
fn a_teach_call_that_fails_does_not_hold_a_refused_class_back() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    let bad = BAD;
    answer(&h, &rid(1), vec![("phase", json!({"class": "Bad", "text": bad}))]);
    let made = h.get("Made:Bad", "at").as_f64().unwrap();
    let key = format!("x-Bad-{}", (made * 1000.0) as i64);
    answer(&h, &teach_rid(&key), vec![("error", json!("no lesson from me"))]);
    assert!(h.exists(&req(2)), "the refusal reaches the watcher");
}

/// a text with a newline in it stays one valid quoted text in the case source
#[test]
fn a_newline_in_a_message_is_escaped_in_the_case_source() {
    let (h, _c) = world(Some("claude"));
    let m = message(&h, "200-q2", "line one\nline two", 1799999999.0);
    let v = h.get(&format!("Case:m-{}", "200-q2"), "view").as_str().unwrap_or("").to_string();
    assert!(v.contains("line one\\nline two") && !v.contains("line one\nline two"), "{m}: {v}");
}
/// asks that each refuse a class never make a case about a case (live: two refused classes naming `IMPORT` in one round collided in `record-mentions`; the refusal became a case whose body named it again: 3000 refused writes and 170 MB at the 12th ask)
#[test]
fn a_run_of_asks_with_refused_classes_makes_no_case_about_a_case_body() {
    let (h, c) = world(Some("claude"));
    let mut t = T0;
    for i in 1..=14u32 {
        failing_box(&h, &format!("Box:{i}"));
        let bad = format!("class Bad{i}(Phase):\n    reply: str\n    reply: str\n\n    @property\n    def shown(self):\n        return self.reply\n");
        t += 5.0; at_time(&c, t);
        answer(&h, &rid(i), vec![("phase", json!({"class": format!("Bad{i}"), "text": bad}))]);
        go(&h, &c, t + 1.0);
    }
    let n = queue(&h).iter().filter(|k| k.contains("CaseBody") || k.contains("Identifier")).count();
    assert_eq!(n, 0, "no case is about a body or an identifier: {:?}", queue(&h).iter().take(3).collect::<Vec<_>>());
}

// ---- the model writes and reads Python (docs/phase.md, cliffvm:docs/python-c1f.md) ---------------------------------------------------

/// the answer to a person, as the model writes it: a class that extends Phase whose setter writes the chat's report
const ANSWER_CHAT: &str = "class AnswerChat(Phase):\n    reply: str\n\n    @property\n    def situations(self):\n        return [{'key': 'a', 'args': {'since': entity('membrane::Chat:main')['newest_unanswered']['at']}}] if (self.factory == True and entity('membrane::Chat:main')['unanswered'] != None) else []\n\n    @on_set('reply')\n    def send(self):\n        if self.reply != None:\n            entity('membrane::Chat:main').report = {'text': self.reply, 'since': self.args['since']}\n";
const JS: &str = "class FixBox extends Phase {\n  get n() { return 1; }\n}\n";

#[test]
fn the_page_names_the_technology_the_python_may_use() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    assert!(shown(&h, 1).contains("Pydantic, Django ORM, APScheduler"), "{}", shown(&h, 1));
    assert!(shown(&h, 1).contains("a situations property lists what needs a run, and each annotated field is what the model fills in for a run"), "{}", shown(&h, 1));
    assert!(shown(&h, 1).contains("The Python here is the seat's own, with quirks of its own: learn them from what it answers."), "{}", shown(&h, 1));
}

#[test]
fn the_model_answers_a_person_with_a_python_class() {
    let (h, _c) = world(Some("claude"));
    message(&h, "100-q1", "boop?", T0 - 1.0);
    assert!(h.exists(&req(1)), "the message is asked");
    answer(&h, &rid(1), vec![("phase", json!({"class": "AnswerChat", "text": ANSWER_CHAT}))]);
    assert_eq!(h.get("Pack:AnswerChat", "good_text").is_string(), true, "the engine accepted the transpiled class: {:?}", h.get("Pack:AnswerChat", "error"));
    assert!(h.get("Pack:AnswerChat", "text").as_str().unwrap_or("").starts_with("PACK AnswerChat 1\nIMPORT "), "the seat wrote the header: {:?}", h.get("Pack:AnswerChat", "text"));
    assert_eq!(h.get("Phase:AnswerChat:a", "state"), json!("asking"), "the class covers the message");
    answer(&h, "ph-Phase-AnswerChat-a", vec![("reply", json!("boop back"))]);
    let m = "membrane::Chat:main:message:1799999999000-r";
    assert!(h.exists(m), "the reply landed in the chat: {:?}", h.get(CHAT, "refused"));
    assert_eq!(h.get(m, "text"), json!("boop back"));
    assert_eq!(h.get("Case:m-100-q1", "open"), json!(false), "the message is answered");
}

/// the model's own mistakes are told in its own lines: a class in JavaScript is the refusal of the class (Made, taught, shown again), with the class as written
#[test]
fn a_class_in_javascript_is_refused_with_the_reason_and_shown_back_as_written() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, &rid(1), vec![("phase", json!({"class": "FixBox", "text": JS}))]);
    assert_eq!(h.exists("Pack:FixBox"), false, "nothing was written to the engine");
    let why = h.get("Made:FixBox", "problem").as_str().unwrap_or("").to_string();
    assert!(why.starts_with("line 1, col ") && why.contains("`extends`: not valid Python"), "the transpiler's words: {why}");
    let key = format!("x-FixBox-{}", (h.get("Made:FixBox", "at").as_f64().unwrap() * 1000.0) as i64);
    let page = h.get(&format!("membrane::LlmMsg:{}:0", teach_rid(&key)), "content").as_str().unwrap_or("").to_string();
    assert!(page.contains("class FixBox extends Phase {") && page.contains("Pack:FixBox.error = \"line 1, col ") && page.contains("not valid Python"), "the class as written, then the reason: {page}");
    answer(&h, &teach_rid(&key), vec![("lesson", json!("write Python"))]);
    assert!(shown(&h, 2).contains("class FixBox extends Phase {") && shown(&h, 2).contains("not valid Python"), "the pile is asked again with the refusal: {}", shown(&h, 2));
}

/// a class the engine refuses after the transpiler took it: the engine's `line N` is the line of the model's Python, not of the c1f behind the seat's header
#[test]
fn an_engine_refusal_of_a_python_class_names_the_line_of_the_python() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, &rid(1), vec![("phase", json!({"class": "Bad", "text": BAD}))]);
    let line = h.get("Phase:default", "made_lines").as_array().unwrap().iter().filter_map(|l| l.as_str()).find(|l| l.contains("Bad")).unwrap().to_string();
    assert!(line.contains("line 3: PROP Bad.reply is declared twice"), "{line}");
    assert!(!line.contains("IMPORT"), "{line}");
}

/// the live text of 12-28 (Haiku on Memo, 13:54): the chat is an id text, `chat_ref` is defined nowhere, so the class loaded and never ran
const CHAT_REF: &str = "from pydantic import BaseModel\n\nclass ChatMessageAnswer(Phase, BaseModel):\n    @property\n    def chat(self):\n        return 'membrane::Chat:main'\n\n    @property\n    def situations(self):\n        return [m for m in self.chat_ref.unanswered if not m.answered]\n\n    @on_set('situations')\n    def run(self, message):\n        self.chat_ref.report = {'text': 'Yes', 'since': message.at}\n";

/// the names a class the model writes may use of its bases are the engine's own definitions of Phase and Entity (nothing is listed by hand)
#[test]
fn the_known_names_are_the_engines_own_definitions_of_phase_and_entity() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    let k = h.get("Phase:default", "known");
    let k: Vec<&str> = k.as_array().unwrap().iter().filter_map(|x| x.as_str()).collect();
    for n in ["args", "state", "factory", "situations", "page", "answered", "summary"] { assert!(k.contains(&n), "{n} is a name of Phase or Entity: {k:?}"); }
    assert!(!k.contains(&"job") && !k.contains(&"problem"), "the default watcher's own getters are not the model's bases: {k:?}");
}

/// a name nothing defines is refused through the real default watcher, in the model's own line, and the refusal is what the page says next
#[test]
fn a_name_the_class_does_not_define_is_refused_with_the_nearest_name_and_told_to_the_model() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, &rid(1), vec![("phase", json!({"class": "ChatMessageAnswer", "text": CHAT_REF}))]);
    let problem = h.get("Made:ChatMessageAnswer", "problem").to_string();
    assert!(problem.contains("no property chat_ref: nothing in this class or its bases defines it. Did you mean chat?"), "{problem}");
    assert!(problem.contains("line 10, col 28"), "the line and column of the model's own Python: {problem}");
    assert!(!h.exists("Pack:ChatMessageAnswer"), "a refused class is not loaded");
    let key = format!("x-ChatMessageAnswer-{}", (h.get("Made:ChatMessageAnswer", "at").as_f64().unwrap() * 1000.0) as i64);
    answer(&h, &teach_rid(&key), vec![("lesson", json!("write the property you define"))]);
    assert!(shown(&h, 2).contains("Did you mean chat?"), "the next page carries the refusal: {}", shown(&h, 2));
}

/// the live text of 12-28 (Haiku on Memo, 14:55): `channel` is defined nowhere, so the class loaded and never ran
const CHANNEL: &str = "class AnswerUnansweredChat(Phase):\n    @property\n    def chat(self):\n        return 'membrane::Chat:main'\n\n    @property\n    def situations(self):\n        return [m for m in channel.chat.unanswered if m.via in ('api', 'chat')]\n\n    @on_set('situations')\n    def run(self, situation):\n        channel.chat.report = {'text': 'Yes, I am here.', 'since': situation.at}\n";

/// a bare name nothing defines is refused through the real default watcher, at its line and column in the model's Python, and the next page carries it
#[test]
fn a_bare_name_nothing_defines_is_refused_and_told_to_the_model() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, &rid(1), vec![("phase", json!({"class": "AnswerUnansweredChat", "text": CHANNEL}))]);
    let problem = h.get("Made:AnswerUnansweredChat", "problem").to_string();
    assert!(problem.contains("line 8, col 28: `channel`: no name channel: a name is a local, a parameter or a loop variable; the class's own properties are self.<name>; entity('<id>') reads any other entity."), "{problem}");
    assert!(!h.exists("Pack:AnswerUnansweredChat"), "a refused class is not loaded");
    let key = format!("x-AnswerUnansweredChat-{}", (h.get("Made:AnswerUnansweredChat", "at").as_f64().unwrap() * 1000.0) as i64);
    answer(&h, &teach_rid(&key), vec![("lesson", json!("a name is a local or self.<name>"))]);
    assert!(shown(&h, 2).contains("no name channel"), "the next page carries the refusal: {}", shown(&h, 2));
}

/// the live text of 12-28 15:44 (Haiku on Memo): the property is written inside the id, so the class read an entity that does not exist and answered nothing
const ID_PROP: &str = "class UnansweredChatAnswer(Phase):\n    @property\n    def situations(self):\n        e = entity('membrane::Chat:main.unanswered')\n        return [e] if e and e.at else []\n\n    @on_set('membrane::Chat:main.unanswered')\n    def run(self, situation):\n        self.reply_text = 'Yes, I am here.'\n";

/// a property written inside an id is refused through the real default watcher, at its line and column, with the rewrite, and the next page carries it
#[test]
fn a_property_written_inside_an_id_is_refused_and_told_to_the_model() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, &rid(1), vec![("phase", json!({"class": "UnansweredChatAnswer", "text": ID_PROP}))]);
    let problem = h.get("Made:UnansweredChatAnswer", "problem").to_string();
    assert!(problem.contains("line 4, col 13: `entity('membrane::Chat:main.unanswered')`: the property is not part of the id. entity('membrane::Chat:main').unanswered reads it, entity('membrane::Chat:main').unanswered = <value> writes it."), "{problem}");
    assert!(problem.contains("@on_set names a property of this class, as in @on_set('situations')"), "{problem}");
    assert!(!h.exists("Pack:UnansweredChatAnswer"), "a refused class is not loaded");
    let key = format!("x-UnansweredChatAnswer-{}", (h.get("Made:UnansweredChatAnswer", "at").as_f64().unwrap() * 1000.0) as i64);
    answer(&h, &teach_rid(&key), vec![("lesson", json!("the id ends where the property starts"))]);
    assert!(shown(&h, 2).contains("the property is not part of the id"), "the next page carries the refusal: {}", shown(&h, 2));
}

// ---- the prediction every class the model defines carries (docs/mind.md, "Predictions") --------------------------------------------------

/// the Teach call of the class the engine or the seat refused is answered, so the pile is asked again
fn teach_refused(h: &Host, class: &str) {
    let key = format!("x-{class}-{}", (h.get(&format!("Made:{class}"), "at").as_f64().unwrap() * 1000.0) as i64);
    answer(h, &teach_rid(&key), vec![("lesson", json!("the answer carries its prediction"))]);
}

const WORKS: &str = "class Works(Phase):\n    reply: str\n\n    @property\n    def situations(self):\n        return []\n\n    @property\n    def shown(self):\n        return self.reply\n";

/// the prediction is optional as a pair: a class answered without `expect` is loaded and makes no prediction (a `within` alone is ignored); an `expect` without its `within` is refused with the reason, and nothing is loaded
#[test]
fn an_answer_with_a_class_and_no_expect_loads_and_makes_no_prediction() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer_raw(&h, &rid(1), vec![("phase", json!({"class": "Works", "text": WORKS}))]);
    assert_eq!(h.get("Made:Works", "problem"), serde_json::Value::Null, "no expect is no problem: {}", h.get("Made:Works", "problem"));
    assert!(h.exists("Pack:Works"), "the class is loaded without a prediction");
    assert!(!h.exists("Prediction:w1"), "nothing was expected, so nothing is predicted");
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer_raw(&h, &rid(1), vec![("phase", json!({"class": "Works", "text": WORKS})), ("within", json!(30))]);
    assert!(h.exists("Pack:Works") && !h.exists("Prediction:w1"), "a within with no expect has nothing to bound: it is ignored");
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer_raw(&h, &rid(1), vec![("phase", json!({"class": "Works", "text": WORKS})), ("expect", json!("entity('Box:1').n == 0"))]);
    let why = h.get("Made:Works", "problem").as_str().unwrap_or("").to_string();
    assert!(why.contains("within"), "an expect with no within: {why}");
    assert!(!h.exists("Pack:Works") && !h.exists("Prediction:w1"));
}

/// `within` is a whole number of seconds; `expect` is a Python expression the transpiler takes, in its own words and not those of the wrapper's lines
#[test]
fn a_prediction_that_is_not_a_whole_number_of_seconds_or_not_an_expression_is_refused() {
    // one seat for each answer: a refusal that says the same is not news, so the same pile is not asked again (docs/mind.md)
    for within in [json!("30"), json!(1.5), json!(-1)] {
        let (h, _c) = world(Some("claude"));
        failing_box(&h, "Box:1");
        answer_raw(&h, &rid(1), vec![("phase", json!({"class": "Works", "text": WORKS})), ("expect", json!("True")), ("within", within.clone())]);
        let why = h.get("Made:Works", "problem").as_str().unwrap_or("").to_string();
        assert!(why.contains("within") && why.contains("whole"), "{within}: {why}");
        assert!(!h.exists("Pack:Works") && !h.exists("Prediction:w1"), "{within}: refused, nothing loaded");
    }
    for (expect, said) in [("entity('Box:1'.n ==", "not valid Python"), ("self.nosuch == 1", "no property nosuch")] {
        let (h, _c) = world(Some("claude"));
        failing_box(&h, "Box:1");
        answer_raw(&h, &rid(1), vec![("phase", json!({"class": "Works", "text": WORKS})), ("expect", json!(expect)), ("within", json!(30))]);
        let why = h.get("Made:Works", "problem").as_str().unwrap_or("").to_string();
        assert!(why.starts_with("expect: ") && why.contains(said) && !why.contains("line 4"), "{expect}: the transpiler's words for the expression, not the wrapper's line: {why}");
        assert!(!h.exists("Pack:Works") && !h.exists("Prediction:w1"));
    }
}

/// a prediction that holds at its deadline is a record and wakes nothing
#[test]
fn a_prediction_that_holds_wakes_nothing() {
    let (h, c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, &rid(1), vec![("phase", json!({"class": "Works", "text": WORKS})), ("expect", json!("entity('Box:1').n == 0")), ("within", json!(30))]);
    assert_eq!(h.get("Prediction:w1", "klass"), json!("Works"));
    assert_eq!(h.get("Prediction:w1", "within"), json!(30));
    let before = queue(&h);
    assert_eq!(h.get("Prediction:w1", "state"), json!("hit"), "it holds at once: the reactor latches a hit as soon as the expression is true");
    go(&h, &c, T0 + 31.0);
    assert_eq!(h.get("Prediction:w1", "state"), json!("hit"), "and stays one");
    assert!(!h.exists("Case:p-Prediction-w1"), "a prediction that holds is no case");
    assert_eq!(queue(&h), before, "the pile did not move");
}

/// a class that loads and does nothing: the prediction fails at its deadline, it is a case of the model's own (taught first), and the pile is asked again with the prediction on its page
#[test]
fn a_prediction_that_fails_opens_a_case_and_the_watcher_is_asked_again() {
    let (h, c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, &rid(1), vec![("phase", json!({"class": "Works", "text": WORKS})), ("expect", json!("entity('Box:1').n == 5")), ("within", json!(30))]);
    assert_eq!(h.get("Prediction:w1", "state"), json!("open"));
    go(&h, &c, T0 + 29.0);
    assert!(!h.exists("Case:p-Prediction-w1"), "not before its second");
    go(&h, &c, T0 + 31.0);
    assert_eq!(h.get("Prediction:w1", "state"), json!("miss"));
    assert_eq!(h.get("Case:p-Prediction-w1", "kind"), json!("prediction"));
    assert_eq!(h.get("Case:p-Prediction-w1", "open"), json!(true));
    let page = shown_of(&h, &teach_rid("p-Prediction-w1"));
    assert!(page.contains("class Works(Phase):") && page.contains("Prediction:w1 = Prediction(") && page.contains("Prediction:w1.reason = \""), "the Teach call is shown the class, the prediction and the reason: {page}");
    assert!(!h.exists(&req(2)), "the model's own case is taught before the watcher sees it");
    answer(&h, &teach_rid("p-Prediction-w1"), vec![("lesson", json!("a class that waits for nothing does nothing"))]);
    assert!(h.exists(&req(2)), "the pile is asked again");
    let next = shown(&h, 2);
    assert!(next.contains("Prediction:w1.reason = \"") && next.contains("n == 5"), "the page says what was expected and what was seen: {next}");
}

/// the case closes when the world becomes what the model expected
#[test]
fn a_failed_prediction_closes_when_it_comes_true() {
    let (h, c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, &rid(1), vec![("phase", json!({"class": "Works", "text": WORKS})), ("expect", json!("entity('Box:1').n == 5")), ("within", json!(30))]);
    go(&h, &c, T0 + 31.0);
    assert_eq!(h.get("Case:p-Prediction-w1", "open"), json!(true));
    h.write("Box:1", "n", json!(5), "person");
    h.pump();
    assert_eq!(h.get("Prediction:w1", "state"), json!("miss"), "the verdict is latched once");
    assert_eq!(h.get("Case:p-Prediction-w1", "open"), json!(false), "it came true");
}

/// the prediction of a class that answers a person: `the chat has nothing unanswered` holds once the reply landed, and fails (a case) when the class ran on nothing
#[test]
fn the_prediction_of_a_class_that_answers_a_person_holds_when_the_reply_lands_and_fails_when_it_does_not() {
    let expect = "len(entity('membrane::Chat:main').unanswered) == 0";
    let (h, c) = world(Some("claude"));
    message(&h, "100-q1", "boop?", T0 - 1.0);
    answer(&h, &rid(1), vec![("phase", json!({"class": "AnswerChat", "text": ANSWER_CHAT})), ("expect", json!(expect)), ("within", json!(30))]);
    answer(&h, "ph-Phase-AnswerChat-a", vec![("reply", json!("boop back"))]);
    go(&h, &c, T0 + 31.0);
    assert_eq!(h.get("Prediction:w1", "state"), json!("hit"), "the person was answered: {}", h.get("Prediction:w1", "reason"));
    let (h, c) = world(Some("claude"));
    message(&h, "100-q1", "boop?", T0 - 1.0);
    answer(&h, &rid(1), vec![("phase", json!({"class": "AnswerChat", "text": ANSWER_CHAT})), ("expect", json!(expect)), ("within", json!(30))]);
    go(&h, &c, T0 + 31.0);
    assert_eq!(h.get("Prediction:w1", "state"), json!("miss"), "the class never answered");
    assert_eq!(h.get("Case:p-Prediction-w1", "open"), json!(true));
    assert!(h.get("Prediction:w1", "reason").as_str().unwrap_or("").contains("AnswerChat expected len(entity('membrane::Chat:main').unanswered) == 0 within 30 s: it gave False"), "{}", h.get("Prediction:w1", "reason"));
}

/// an expression that cannot be read when its time comes (an entity that does not exist) fails the prediction with the engine's reason, and is no `error` case of its own
#[test]
fn an_expression_that_cannot_be_read_fails_the_prediction_with_the_reason() {
    let (h, c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, &rid(1), vec![("phase", json!({"class": "Works", "text": WORKS})), ("expect", json!("1 / entity('Box:1').n == 1")), ("within", json!(30))]);
    go(&h, &c, T0 + 30.0);
    go(&h, &c, T0 + 32.0);
    assert_eq!(h.get("Prediction:w1", "state"), json!("miss"));
    let reason = h.get("Prediction:w1", "reason").as_str().unwrap_or("").to_string();
    assert!(reason.contains("it failed:") && reason.contains("division by zero"), "{reason}");
    assert!(!h.exists("Case:e-Prediction-w1-seen") && !h.exists("Case:e-Prediction-w1-state") && !h.exists("Case:e-Prediction-w1-reason"), "the failure is the prediction's, not a case of a failing getter");
}

/// a seat that was down when a deadline passed reads the verdict when it starts (the clock is past `by`): a miss with what the expression gave, not a silent open
#[test]
fn a_prediction_whose_time_passed_while_the_seat_was_down_is_judged_when_the_seat_starts() {
    let c: Time = Arc::new(AtomicU64::new(T0.to_bits()));
    let store = std::env::temp_dir().join(format!("mind-{}-{}.sqlite3", std::process::id(), common::unique()));
    let h = open_world(&store, &c, Some("claude"), true);
    failing_box(&h, "Box:1");
    answer(&h, &rid(1), vec![("phase", json!({"class": "Works", "text": WORKS})), ("expect", json!("entity('Box:1').n == 5")), ("within", json!(30))]);
    assert_eq!(h.get("Prediction:w1", "state"), json!("open"));
    go(&h, &c, T0 + 1.0);
    drop(h);
    at_time(&c, T0 + 300.0);
    let h = open_world(&store, &c, Some("claude"), false);
    h.pump();
    go(&h, &c, T0 + 301.0);
    go(&h, &c, T0 + 302.0);
    assert_eq!(h.get("Prediction:w1", "state"), json!("miss"), "nothing was observed by its time");
    let reason = h.get("Prediction:w1", "reason").as_str().unwrap_or("").to_string();
    assert!(reason.contains("Works expected entity('Box:1').n == 5 within 30 s: it gave"), "{reason}");
    assert!(!h.exists("Case:e-Prediction-w1-holds") && !h.exists("Case:e-Prediction-w1-verdict"), "no case of a getter under it: a missed prediction is its own kind of case");
}

/// the mind is loaded together with the reactor pack and the packs it imports: a class the mind declares that another pack owns refuses the whole pack (live 12-28: `declares on Prediction, which belongs to pack reactor`, the seat had no mind), and a world without the reactor never saw it
#[test]
fn the_mind_pack_loads_with_the_reactor_pack_of_the_seat() {
    let (h, _c) = world(Some("claude"));
    assert_eq!(h.get("Pack:reactor", "loaded"), json!(true), "the reactor is in the world");
    assert_eq!(h.get("Pack:mind", "loaded"), json!(true), "the mind loaded beside it");
}

/// the live texts of 12-28 18:02 (Haiku on Memo): a field the model is to fill in that nothing reads, and an entity id that is no id; both loaded and answered nobody
const UNREAD_LIVE: &str = "class ChatAnswerFinal(Phase):\n    @property\n    def situations(self):\n        return [m for m in entity('membrane::Chat:main').unanswered]\n\n    # the model fills this in: the reply text for the chat report\n    text: str\n";
const NOID_LIVE: &str = "class AnswerChat(Phase):\n    @property\n    def situations(self):\n        return [m for m in entity('Chat_main').unanswered]\n";

#[test]
fn a_field_nothing_reads_is_refused_through_the_default_watcher_with_the_rewrite() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, &rid(1), vec![("phase", json!({"class": "ChatAnswerFinal", "text": UNREAD_LIVE})), ("expect", json!("1 == 1")), ("within", json!(30))]);
    let problem = h.get("Made:ChatAnswerFinal", "problem").to_string();
    assert!(problem.contains("line 7, col 5: `text: str`: field text is never read: an @on_set('text') acts on what the model fills in, e.g. entity('membrane::Chat:main').<prop> = self.text"), "{problem}");
    assert!(!h.exists("Pack:ChatAnswerFinal"), "a refused class is not loaded");
}

#[test]
fn an_entity_text_that_is_no_id_is_refused_through_the_default_watcher() {
    let (h, _c) = world(Some("claude"));
    failing_box(&h, "Box:1");
    answer(&h, &rid(1), vec![("phase", json!({"class": "AnswerChat", "text": NOID_LIVE})), ("expect", json!("1 == 1")), ("within", json!(30))]);
    let problem = h.get("Made:AnswerChat", "problem").to_string();
    assert!(problem.contains("line 4, col 28: `entity('Chat_main')`: no such entity: an id is Class:key or ns::Class:key."), "{problem}");
    assert!(!h.exists("Pack:AnswerChat"), "a refused class is not loaded");
}

/// the page of the default watcher costs the same few steps for every line of the pile (live 12-28: 200 cases and 50 made classes made `page` exceed the engine's 100000 steps, each failure was a case, each case an ask)
#[test]
fn the_page_of_the_default_watcher_fits_the_engines_budget_at_the_size_of_a_grown_pile() {
    cliffvm::expr::set_eval_budget(None);
    let (h, _c) = world(None);
    for i in 0..200 { failing_box(&h, &format!("Box:{i}")); }
    for i in 0..50 {
        let k = format!("RefusedWrite{i}");
        h.born(&format!("Made:{k}"), "Made", props(json!({"klass": k, "full": "class X(Phase):\n    @property\n    def situations(self):\n        return [x for x in []]\n", "problem": "line 3: no name xx", "at": 5.0})), "person");
        h.pump();
    }
    h.born("Peer:claude", "Peer", props(json!({"context": 200000})), "person"); h.pump();
    h.write(CHAT, "server", json!("claude"), "person");
    h.pump();
    assert!(queue(&h).len() >= 200, "the pile");
    assert_eq!(h.get("Phase:Default:w1", "failed"), json!(null), "the page of the first ask failed: {}", h.get("Phase:Default:w1", "failed"));
    assert!(!shown(&h, 1).is_empty(), "the model is shown the page");
}

/// a Default run whose page fails: the failure stays on the run, it is no case and asks nothing (live 12-28: each failed page was a case, each case a new run whose page failed)
#[test]
fn a_default_run_whose_page_fails_is_no_case_and_asks_nothing() {
    let (h, _c) = world(None);
    for i in 0..5 { failing_box(&h, &format!("Box:{i}")); }
    cliffvm::expr::set_eval_budget(Some(300));
    h.write(CHAT, "server", json!("claude"), "person");
    h.pump();
    cliffvm::expr::set_eval_budget(None);
    let failed = h.get("Phase:Default:w1", "failed");
    assert!(failed.as_object().map_or(false, |o| !o.is_empty()), "a getter of the run failed (the test's own budget): {failed}");
    h.pump();
    let q = queue(&h);
    assert!(q.iter().all(|c| !c.contains("Phase-")), "no case of a phase run: {q:?}");
    assert!(!h.exists(&req(2)), "the failed run asks nothing more");
    assert!(!h.exists("Phase:Default:w2"), "and makes no run");
}

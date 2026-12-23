//! ONE recall on SemText (#1143, operator 2026-11-15): `SemText.recall` is what the banner part (`Banner:recall`) and a `Memory` note both read. The ask is the SemText
//! itself; the recall finds the rest in the graph: for a chat text, a WINDOW of the chat's last texts counting back from the ask (its message bodies and answer bodies in
//! chat order), each step back counting half as much as the step before it; for any other text (a Memory note) the window is the text alone. The edge lane weighs the
//! shared Word/Identifier/Path entities by that scale; the ask itself is never a hit (recent chat texts are: the model gets no chat history); near duplicates merge; no score
//! cut-off. Every test runs on the SHIPPED packs of the barest seat, in process, with no model server (receipts are written by the test).
mod common;

use cliffvm::host::{self, Host, Options};
use serde_json::{json, Map, Value as J};
use std::path::PathBuf;

fn repo() -> PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }

/// `Box.go` makes a chat message as the chat does (message, body, mention, turn, and the chat's two-way list `prev`/`next`/`last`, linked like the chat setter so the recall's
/// window walks back through them); `Box.ans` makes its answer's body as chat_turn does; `Leaf.go` makes a text that is not the chat's
const MAKER: &str = "PACK srmaker 1\nIMPORT semtext 1\nIMPORT chat 1\n\
Box.go on-setter make:\n  ALWAYS:\n    membrane::Chat:main:message[this.k] = ChatMessage(text: this.t, at: this.at)\n    membrane::Chat:main:message[this.k]:body = SemText(text: this.t)\n    membrane::Chat:main:message[this.k]:body.mention = True\n    membrane::Chat:main:message[this.k]:turn = ChatTurn(message: 'membrane::Chat:main:message:' + this.k, queued_at: this.at)\n    FOR p IN [x for x in [${'membrane::Chat:main'}['last']] if x != None]:\n      membrane::Chat:main:message[this.k].prev = p\n      (p).next = 'membrane::Chat:main:message:' + this.k\n    membrane::Chat:main.last = 'membrane::Chat:main:message:' + this.k\n\
Box.ans on-setter answer:\n  WHEN this.ans != None:\n    membrane::Chat:main:message[this.k]:turn:response:body = SemText(text: this.ans)\n    membrane::Chat:main:message[this.k]:turn:response:body.mention = True\n\
Leaf.go on-setter leaf:\n  WHEN this.go != None:\n    Leaf:x[this.k]:body = SemText(text: this.go)\n    Leaf:x[this.k]:body.mention = True\n";

/// a seat with a store (the packs load as the barest seat's) and its drivers on; no model server
fn seat() -> Host { seat_opts(&props(json!({"chat_claude_bin": "/usr/bin/true", "seat_default": "claude", "chat_auth": "login"})), true) }
/// a seat with no store and no drivers: the receipts are the test's
fn seat_with(facts: &Map<String, J>) -> Host { seat_opts(facts, false) }
fn seat_opts(facts: &Map<String, J>, store: bool) -> Host {
    cliffvm::expr::set_eval_time_ms(Some(10_000));
    let file = store.then(|| {
        // the clock alone can give two parallel tests one name (it ticks in microseconds here): a counter keeps each store its own
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = common::unique();
        let s = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        std::env::temp_dir().join(format!("semrecall-{}-{n}-{s}.sqlite", std::process::id())).to_str().unwrap().to_string()
    });
    let mut o = Options::new(file);
    o.effects = store;
    let h = Host::open(o).unwrap();
    let r = repo();
    for (i, n) in common::seat_packs(&r, &["entityrecall", "movelog"], &["mood"]).iter().enumerate() {
        h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), i == 0).unwrap_or_else(|e| panic!("{n}: {e}"));
    }
    let l = h.load_app(&r.join("membrane/apps/barest.c1f"), false).unwrap();
    assert!(l.msgs.is_empty(), "the app loads clean: {:?}", l.msgs);
    h.load_pack("srmaker", MAKER).unwrap();
    h.rebuild();
    host::boot_started(&h, facts, true);
    h.pump();
    h
}
const M: &str = "membrane::Chat:main:message:";
fn body(id: &str) -> String { format!("{M}{id}:body") }
/// a message (with no answer yet) and, when `answer` is some, its answer
fn turn(h: &Host, id: &str, text: &str, answer: Option<&str>, at: f64) {
    h.born(&format!("Box:{id}"), "Box", props(json!({"k": id, "t": text, "at": at})), "person"); h.pump();
    h.write(&format!("Box:{id}"), "go", json!(true), "person"); h.pump();
    if let Some(a) = answer { h.write(&format!("Box:{id}"), "ans", json!(a), "person"); h.pump(); }
}
/// a text that is not the chat's (`Leaf:x:<k>:body`)
fn leaf(h: &Host, k: &str, text: &str) {
    h.born(&format!("Leaf:{k}"), "Leaf", props(json!({"k": k})), "person"); h.pump();
    h.write(&format!("Leaf:{k}"), "go", json!(text), "person"); h.pump();
}
/// the recall of a text, asked the way the banner part asks it (`recall_on`), after the store has answered
fn recall(h: &Host, eid: &str) -> Vec<J> {
    h.write(eid, "recall_on", json!(true), "person");
    for _ in 0..50 { h.pump(); if h.get(eid, "recall").is_array() { break; } std::thread::sleep(std::time::Duration::from_millis(20)); }
    h.get(eid, "recall").as_array().unwrap_or_else(|| panic!("no recall on {eid}: {}", h.get(eid, "recall"))).clone()
}
fn texts(rows: &[J]) -> Vec<String> { rows.iter().map(|r| r["text"].as_str().unwrap_or("").to_string()).collect() }
fn pos(rows: &[J], needle: &str) -> Option<usize> { texts(rows).iter().position(|t| t.contains(needle)) }


/// the native `recall(ask)` (cliffvm:src/recall.rs, docs/recall-tool.md) answers what the c1f `SemText.recall` answers: every row, every number
fn born_text(h: &Host, eid: &str, text: &str) {
    h.born(eid, "SemText", props(json!({"text": text})), "person"); h.pump();
    h.write(eid, "mention", json!(true), "person"); h.pump();
}
fn vector(h: &Host, of: &str, start: u64, v: J) {
    let ve = format!("Vector:of:{}:s:{start}", of.replace("::", "/"));
    h.born(&ve, "Vector", props(json!({"of": of, "start": start})), "person");
    h.write(&ve, "v", v, "person"); h.pump();
}
fn rows(v: J) -> Vec<(String, i64, String, f64, f64, f64)> {
    v.as_array().unwrap_or_else(|| panic!("not a list of rows: {v}")).iter().map(|r| (r["semtext"].as_str().unwrap().to_string(), r["start"].as_i64().unwrap(), r["text"].as_str().unwrap().to_string(), r["score"].as_f64().unwrap(), r["sim"].as_f64().unwrap(), r["overlap"].as_f64().unwrap())).collect()
}
fn same(c1f: J, native: J, what: &str) {
    let (a, b) = (rows(c1f), rows(native));
    assert_eq!(a.len(), b.len(), "{what}: the same number of rows\n c1f   {a:?}\n native {b:?}");
    for (x, y) in a.iter().zip(&b) {
        assert!(x.0 == y.0 && x.1 == y.1 && x.2 == y.2, "{what}: the same row in the same place\n c1f   {x:?}\n native {y:?}");
        assert!((x.3 - y.3).abs() < 1e-9 && (x.4 - y.4).abs() < 1e-6 && (x.5 - y.5).abs() < 1e-9, "{what}: the same numbers\n c1f   {x:?}\n native {y:?}");
    }
}
fn both(h: &Host, ask: &str) -> (J, J) {
    h.write(ask, "recall_on", json!(true), "person");
    for _ in 0..60 { h.pump(); if h.get(ask, "recall").is_array() { break; } std::thread::sleep(std::time::Duration::from_millis(20)); }
    (h.get(ask, "recall"), h.get(ask, "nat"))
}

#[test]
fn the_shared_words_lane_alone_ranks_like_the_c1f() {
    let h = seat();
    h.load_pack("natprobe", "PACK natprobe 1\nIMPORT semtext 1\nSemText.nat lazy getter: recall(this.eid)\n").unwrap(); h.rebuild(); h.pump();
    for (k, t) in [("a", "Wombats dig burrows near the creek."), ("b", "Koalas sleep in eucalyptus trees."), ("c", "Wombats sleep in burrows by day."), ("d", "Tides turn twice a day."), ("e", "Wombats dig burrows near the creek!")] {
        born_text(&h, &format!("Leaf:x:{k}:body"), t);
    }
    let (c, n) = both(&h, "Leaf:x:c:body");
    assert!(c.as_array().map_or(false, |a| !a.is_empty()), "the c1f has rows to compare: {c}");
    same(c, n, "edge lane, vote, rerank, merge");
}

#[test]
fn the_meaning_lane_and_the_edge_lane_vote_together_like_the_c1f() {
    let h = seat();
    h.load_pack("natprobe", "PACK natprobe 1\nIMPORT semtext 1\nSemText.nat lazy getter: recall(this.eid)\n").unwrap(); h.rebuild(); h.pump();
    let texts = [("a", "Wombats dig burrows near the creek.", [1.0, 0.0, 0.0]), ("b", "Koalas sleep in eucalyptus trees.", [0.0, 1.0, 0.0]), ("c", "Wombats sleep in burrows by day.", [0.6, 0.8, 0.0]),
        ("d", "Tides turn twice a day.", [0.0, 0.0, 1.0]), ("e", "Marsupials rest below ground.", [0.7, 0.7, 0.1])];
    for (k, t, v) in texts { let e = format!("Leaf:x:{k}:body"); born_text(&h, &e, t); vector(&h, &e, 0, json!(v)); }
    let (c, n) = both(&h, "Leaf:x:c:body");
    assert!(rows(c.clone()).iter().any(|r| r.4 > 0.0), "the c1f has a meaning score: {c}");
    same(c, n, "both lanes");
}

/// a chat message as the chat setter leaves it: the message (`prev` the one before), its body, and the answer's body when there is one
fn chat_msg(h: &Host, k: &str, prev: Option<&str>, text: &str, at: f64) {
    let mut p = props(json!({"text": text, "at": at}));
    if let Some(q) = prev { p.insert("prev".into(), json!(format!("{M}{q}"))); }
    h.born(&format!("{M}{k}"), "ChatMessage", p, "person"); h.pump();
    born_text(h, &format!("{M}{k}:body"), text);
}

#[test]
fn a_chat_ask_reads_the_window_back_through_prev_like_the_c1f() {
    let h = seat();
    h.load_pack("natprobe", "PACK natprobe 1\nIMPORT semtext 1\nSemText.nat lazy getter: recall(this.eid)\n").unwrap(); h.rebuild(); h.pump();
    born_text(&h, "Leaf:x:w:body", "Wombats dig burrows.");
    born_text(&h, "Leaf:x:t:body", "Tides turn twice a day.");
    chat_msg(&h, "m1", None, "Hello there.", 1.0);
    chat_msg(&h, "m2", Some("m1"), "Tell me about wombats.", 2.0);
    chat_msg(&h, "m3", Some("m2"), "Nice day for tides.", 3.0);
    chat_msg(&h, "m4", Some("m3"), "And their homes?", 4.0);
    let (c, n) = both(&h, &format!("{M}m4:body"));
    assert!(rows(c.clone()).iter().any(|r| r.2.contains("Wombats dig")), "the c1f reads the message before the ask through the window: {c}");
    same(c, n, "the window");
}

#[test]
fn entity_recall_votes_like_the_c1f() {
    let h = seat();
    h.load_pack("natprobe", "PACK natprobe 1\nIMPORT semtext 1\nIMPORT entityrecall 1\nSemText.nat lazy getter: recall(this.eid)\n").unwrap(); h.rebuild(); h.pump();
    let texts = [("a", "Wombats dig burrows near the creek.", [1.0, 0.0, 0.0]), ("b", "Koalas sleep in eucalyptus trees.", [0.0, 1.0, 0.0]), ("c", "Wombats sleep in burrows by day.", [0.6, 0.8, 0.0]), ("d", "Tides turn twice a day.", [0.0, 0.0, 1.0])];
    for (k, t, v) in texts { let e = format!("Leaf:x:{k}:body"); born_text(&h, &e, t); vector(&h, &e, 0, json!(v)); }
    // two things have a state; the text `a` moved `wombat` (a recorded move) and `b` moved `koala`
    for (word, v) in [("wombat", json!([0.9, 0.1, 0.0])), ("koala", json!([0.1, 0.9, 0.0]))] {
        let st = format!("FieldState:Word:lemma:{word}");
        h.born(&st, "FieldState", props(json!({"of": format!("Word:lemma:{word}"), "n": 3})), "person"); h.pump();
        h.write(&st, "v", v, "person"); h.pump();
    }
    h.write("Leaf:x:a:body", "field_n", json!(1), "person");
    h.write("Leaf:x:a:body", "field_moves", json!([{"e": "Word:lemma:wombat", "s": 0, "m": 0.7}]), "person");
    h.write("Leaf:x:b:body", "field_n", json!(1), "person");
    h.write("Leaf:x:b:body", "field_moves", json!([{"e": "Word:lemma:koala", "s": 0, "m": 0.4}]), "person");
    h.pump();
    let (c, n) = both(&h, "Leaf:x:c:body");
    let ev = h.get("Leaf:x:c:body", "entity_votes");
    assert!(ev.as_array().map_or(false, |a| !a.is_empty()), "the c1f entity recall has votes to compare: {ev}");
    same(c, n, "the vote with entity recall");
}

#[test]
fn the_move_log_votes_like_the_c1f() {
    let h = seat();
    h.load_pack("natprobe", "PACK natprobe 1\nIMPORT semtext 1\nIMPORT movelog 1\nSemText.nat lazy getter: recall(this.eid)\n").unwrap(); h.rebuild(); h.pump();
    for (k, t) in [("a", "Wombats dig burrows near the creek."), ("b", "Koalas sleep in eucalyptus trees."), ("c", "Wombats sleep in burrows by day."), ("d", "Tides turn twice a day.")] { born_text(&h, &format!("Leaf:x:{k}:body"), t); }
    // N = 4 events; `wombat` is held by a (move 0.8) and d (0.2), `burrow` by a (0.5): the rarer a thing, the more its moves weigh
    h.born("MoveLog:all", "MoveLog", props(json!({"of": "all"})), "person"); h.pump();
    h.write("MoveLog:all", "n", json!(4), "person");
    h.write("Word:lemma:wombat", "ml_held_by", json!([{"t": "Leaf:x:a:body", "h": 0.8}, {"t": "Leaf:x:d:body", "h": 0.2}]), "person");
    h.write("Word:lemma:burrow", "ml_held_by", json!([{"t": "Leaf:x:a:body", "h": 0.5}]), "person");
    h.write("Leaf:x:a:body", "field_moves", json!([{"e": "Word:lemma:wombat", "s": 0, "m": 0.8}, {"e": "Word:lemma:burrow", "s": 0, "m": 0.5}]), "person");
    h.write("Leaf:x:d:body", "field_moves", json!([{"e": "Word:lemma:wombat", "s": 0, "m": 0.2}]), "person");
    h.pump();
    let (c, n) = both(&h, "Leaf:x:c:body");
    let ml = h.get("Leaf:x:c:body", "movelog_votes");
    assert!(ml.as_array().map_or(false, |a| !a.is_empty()), "the c1f move log has votes to compare: {ml}");
    same(c, n, "the vote with the move log");
}

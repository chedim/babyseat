//! Sentence vectors (#1143, stage 1 of the semantic field; membrane/packs/embed.c1f): every sentence of EVERY SemText (asked when its text is written, no flag: the `ask` of the scratch pack below writes
//! the old `embed` flag, which nothing reads now) or found in the store (the backlog: the bodies of the imported history) gets a vector, made by the local model server through the Fetch driver
//! (`POST <seat_backend>/api/embed {model, input}`), stored as `Vector:of:<key>:s:<start>`, by a gentle one-request-at-a-time queue that waits while a chat turn runs.
//! There is NEVER a real model server here: the receipts are written by the test (the Fetch driver's own writes), or, in the two end-to-end tests, a tiny HTTP server in this file answers.
mod common;

use cliffvm::host::{boot_started, Host, Options};
use serde_json::{json, Map, Value as J};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn repo() -> PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }

/// scratch packs on top of the seat: `Box.say` makes a chat body (`Chat:main:message:<id>:body`) with the text, `Box.ask` asks for its vectors (what the chat does), `Box.turn` makes a turn
const MAKER: &str = "PACK embmaker 1\nIMPORT semtext 1\nIMPORT mentions 1\nIMPORT chat 1\nIMPORT vector 1\nProbe.back getter: [${e}['v'] for e in this.eids]\n\
Box.say on-setter say:\n  WHEN this.say != None:\n    membrane::Chat:main:message[${this.say}['id']]:body = SemText(text: ${this.say}['text'])\n\
Box.ask on-setter ask:\n  WHEN this.ask != None:\n    membrane::Chat:main:message[this.ask]:body.embed = True\n\
Box.note on-setter note:\n  WHEN this.note != None:\n    (this.note[0]) = Memory(text: this.note[1])\nBox.tsay on-setter tsay:\n  WHEN this.tsay != None:\n    (this.tsay[0]) = SemText(text: this.tsay[1])\nBox.drop on-setter drop:\n  WHEN this.drop != None:\n    (membrane::Chat:main:message[this.drop]:body).retire = True\nBox.sturn on-setter sturn:\n  WHEN this.sturn != None:\n    membrane::Chat:session[\'s1\']:message[this.sturn]:turn = ChatTurn(message: 1, queued_at: 1)\n\
Box.turn on-setter turn:\n  WHEN this.turn != None:\n    membrane::Chat:main:message[this.turn]:turn = ChatTurn(message: 'membrane::Chat:main:message:' + this.turn, queued_at: 1)\n";

fn load(h: &Host, extra: &str) { load_skip(h, extra, &[]) }
/// the seat's packs but those named (`embed`: a store from before the sentence vectors, whose texts no ask ever named)
fn load_skip(h: &Host, extra: &str, skip: &[&str]) {
    let r = repo();
    let skip: Vec<&str> = skip.iter().copied().chain(["mood"]).collect();
    let names = common::seat_packs(&r, &[], &skip);
    for (i, n) in names.iter().enumerate() { h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), i == 0).unwrap_or_else(|e| panic!("{n}: {e}")); }
    h.load_app(&r.join("membrane/packs/launcher.c1f"), false).unwrap();
    h.load_app(&r.join("membrane/apps/barest.c1f"), false).unwrap();
    h.load_pack("embmaker", MAKER).unwrap();
    let _ = extra;
    h.rebuild();
}
fn open(file: Option<&str>, effects: bool) -> common::PeerHost {
    cliffvm::expr::set_eval_time_ms(Some(10_000));
    let mut o = Options::new(file.map(String::from));
    o.effects = effects;
    common::open_with_http(o)
}
const BACKEND: &str = "http://127.0.0.1:9";
/// a seat whose model server is nowhere (the receipts are the test's)
fn seat() -> common::PeerHost { seat_with(&[]) }
fn seat_with(facts: &[(&str, &str)]) -> common::PeerHost {
    let h = open(None, false);
    load(&h, "");
    start(&h, facts);
    h
}
fn start(h: &Host, facts: &[(&str, &str)]) {
    let mut f = Map::new();
    f.insert("seat_backend".into(), json!(BACKEND));
    for (k, v) in facts { f.insert((*k).into(), json!(v)); }
    boot_started(h, &f, true);
    h.born("Vm:http", "Vm", props(json!({"kind": "peer", "link": "up"})), "person");
    h.pump();
}
fn box_(h: &Host) { h.born("Box:a", "Box", props(json!({})), "person"); }
fn say(h: &Host, id: &str, text: &str, ask: bool) {
    h.write("Box:a", "say", json!({"id": id, "text": text}), "person");
    h.pump();
    if ask { h.write("Box:a", "ask", json!(id), "person"); h.pump(); }
}
fn body(id: &str) -> String { format!("membrane::Chat:main:message:{id}:body") }
fn vec_eid(id: &str, start: usize) -> String { format!("Vector:of:membrane/Chat:main:message:{id}:body:s:{start}") }
const Q: &str = "membrane::Embed:queue";
/// the request that is out: the engine consumes a driver write (`Fetch:embed.request` reads empty once it is sent), so the queue's own `inflight` is what is read here; the request itself is checked end to end below
fn request(h: &Host) -> J {
    let j = h.get(Q, "inflight");
    if j.is_null() || h.get(Q, "flying") != json!(true) { return J::Null; }
    json!({"id": j["id"], "url": j["url"], "method": "POST", "body": {"model": j["model"], "input": j["unc"].as_array().unwrap().iter().map(|x| x["text"].clone()).collect::<Vec<_>>()}})
}
fn seq(h: &Host) -> J { h.get(Q, "seq") }
fn inputs(h: &Host) -> Vec<String> { request(h)["body"]["input"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect() }
/// the deterministic vector of a sentence (dimension 3)
fn vector(t: &str) -> Vec<f64> { vec![t.len() as f64, (t.bytes().map(|b| b as u64).sum::<u64>() % 7) as f64, 1.0] }
/// the model server's receipt for the request now out
fn answer(h: &Host) {
    let r = request(h);
    let embeddings: Vec<Vec<f64>> = inputs(h).iter().map(|t| vector(t)).collect();
    receipt(h, &r["id"], json!({"id": r["id"], "status": "ok", "rc": 0, "head": "HTTP/1.1 200 OK", "http_status": 200, "headers": {}, "body": json!({"model": "m", "embeddings": embeddings}).to_string()}));
}
fn receipt(h: &Host, _id: &J, rec: J) { h.write("Fetch:embed", "request_result", rec, "driver:request"); h.pump(); }
fn sentences(n: usize) -> String { (1..=n).map(|i| format!("Sentence number {i} is here.")).collect::<Vec<_>>().join(" ") }
fn state(h: &Host) -> J { h.get(Q, "state") }
/// the numbers of some vectors as a rule reads them (the row holds a summary only: the vector pack keeps them in its own store)
fn back(h: &Host, eids: &[String]) -> Vec<J> {
    let n = h.snapshot().keys().filter(|k| k.starts_with("Probe:")).count();
    let p = format!("Probe:p{n}");
    h.born(&p, "Probe", props(json!({"eids": eids})), "person");
    h.pump();
    h.get(&p, "back").as_array().unwrap().clone()
}

#[test]
fn an_ask_makes_one_request_for_the_sentences_with_the_default_model() {
    let h = seat();
    box_(&h);
    say(&h, "m1", "Dogs chase cats. Cats climb trees.", true);
    let r = request(&h);
    assert_eq!(r["url"], json!(format!("{BACKEND}/api/embed")), "{r}");
    assert_eq!(r["method"], json!("POST"));
    assert_eq!(r["body"]["model"], json!("mxbai-embed-large"), "the launcher's default model");
    assert_eq!(inputs(&h), ["Dogs chase cats.", "Cats climb trees."]);
    assert_eq!(state(&h), json!("working"));
}

#[test]
fn nothing_is_sent_before_the_http_peers_link_is_up_and_the_request_goes_out_when_it_is() {
    // the seat starts before the http peer says hello: a send made then is refused ("http is not connected"), gets no receipt, and the queue would stay in flight for the run
    cliffvm::expr::set_eval_time_ms(Some(10_000));
    let dir = tmp("late-link");
    let h = open(Some(dir.join("seat.sqlite").to_str().unwrap()), true);
    h.set_linked("http", false);
    load(&h, "");
    start(&h, &[]);
    h.write("Vm:http", "link", json!("gone"), "person");
    h.pump();
    box_(&h);
    say(&h, "m1", "Dogs chase cats.", true);
    assert_eq!(h.get("Fetch:embed", "refused"), J::Null, "no send was made, so none was refused: {}", h.get("Fetch:embed", "refused"));
    assert_eq!(request(&h), J::Null, "nothing is in flight while the link is down");
    // the peer says hello: the driver opens the namespace and writes the link
    h.set_linked("http", true);
    h.write("Vm:http", "link", json!("up"), "person");
    h.pump();
    assert_eq!(inputs(&h), ["Dogs chase cats."], "the request went out when the link came up");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_send_refused_in_the_instant_the_link_comes_up_is_a_failed_request_that_the_next_event_sends_again() {
    // the live seat's state: the peer's hello is written to `Vm:http.link` a moment before the namespace opens for writes, so the send the link opened is refused ("http is not connected") and gets no receipt: the queue must take the refusal as the failure it is
    cliffvm::expr::set_eval_time_ms(Some(10_000));
    let dir = tmp("refused-send");
    let h = open(Some(dir.join("seat.sqlite").to_str().unwrap()), true);
    h.set_linked("http", false);
    load(&h, "");
    start(&h, &[]);
    h.write("Vm:http", "link", json!("gone"), "person");
    h.pump();
    box_(&h);
    say(&h, "m1", "Dogs chase cats.", true);
    h.write("Vm:http", "link", json!("up"), "person");   // the link says up, the namespace is not open yet: the send is refused
    h.pump();
    assert_eq!(state(&h), json!("stuck"), "the refused send is a failure the queue shows: {}", h.get(Q, "line"));
    assert!(h.get(Q, "reason").as_str().unwrap_or("").contains("not connected"), "{}", h.get(Q, "reason"));
    assert_eq!(request(&h), J::Null, "nothing is in flight for ever");
    // the namespace opens; the next event (a chat message) is the next quiet moment
    h.set_linked("http", true);
    h.born("Doorbell:chat", "Doorbell", props(json!({"at": 1796000000.5})), "person");
    h.pump();
    assert_eq!(inputs(&h), ["Dogs chase cats."], "the request goes out again");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_start_can_set_a_link_the_last_run_stored_up_to_gone_so_the_first_send_waits_for_the_hello() {
    // the live seat's state at a restart: `Vm:http.link` is `up` in the store; the start sets it `gone` (the reactor pack's start setter, which needs IMPORT link to write a Vm), so the queue's link gate is shut until the peer says hello
    cliffvm::expr::set_eval_time_ms(Some(10_000));
    let dir = tmp("stale-link");
    let h = open(Some(dir.join("seat.sqlite").to_str().unwrap()), true);
    h.set_linked("http", false);
    load(&h, "");
    h.born("Vm:http", "Vm", props(json!({"kind": "peer", "link": "up"})), "person");
    h.pump();
    let mut f = Map::new();
    f.insert("seat_backend".into(), json!(BACKEND));
    boot_started(&h, &f, true);
    h.pump();
    assert_eq!(h.get("Boot:seat", "refused"), J::Null, "the start's setters all ran");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_embed_model_fact_wins_over_the_default() {
    let h = seat_with(&[("embed_model", "nomic-embed-text")]);
    box_(&h);
    say(&h, "m1", "One sentence.", true);
    assert_eq!(request(&h)["body"]["model"], json!("nomic-embed-text"));
}

#[test]
fn the_receipt_becomes_vector_entities_the_text_is_marked_and_the_ask_is_gone() {
    let h = seat();
    box_(&h);
    say(&h, "m1", "Dogs chase cats. Cats climb trees.", true);
    answer(&h);
    for (start, t) in [(0usize, "Dogs chase cats."), (17, "Cats climb trees.")] {
        let e = vec_eid("m1", start);
        assert_eq!(h.get(&e, "of"), json!(body("m1")), "{e}");
        assert_eq!(h.get(&e, "start"), json!(start));
        assert_eq!(back(&h, &[e.clone()]), [json!(vector(t))], "{e}");
    }
    assert_eq!(h.get(&body("m1"), "embedded"), json!(true));
    assert!(!h.snapshot().keys().any(|k| k.starts_with("membrane::Embed:ask:")), "the ask is retired: {:?}", h.snapshot().keys().filter(|k| k.contains("Embed")).collect::<Vec<_>>());
    assert_eq!(state(&h), json!("idle"));
}

#[test]
fn waiting_asks_go_oldest_first_so_the_vectors_land_in_text_order() {
    // the field (packs/field.c1f) moves its entities as the vectors land: a message's body must land before the answer asked after it
    let h = seat();
    hold_link(&h);
    box_(&h);
    say(&h, "m1", "First one is out.", true);
    say(&h, "z2", "Asked second.", true);
    std::thread::sleep(Duration::from_millis(5));
    say(&h, "a3", "Asked third.", true);
    open_link(&h);
    assert_eq!(inputs(&h), ["First one is out.", "Asked second.", "Asked third."], "the order is the ask's time, not the id (z2 sorts after a3), and the three ride in one request");
}

#[test]
fn an_ask_whose_text_is_gone_does_not_hold_the_queue_it_is_let_go_and_the_next_text_is_sent() {
    // the wedge on the Lenovo (2026-12-25): the oldest asks named notes (`Memory:rq-...`) that were dropped; their text is "not known" for ever and the queue waits for the first text not known
    let h = seat();
    h.write("Vm:http", "link", json!("gone"), "person");
    h.pump();
    box_(&h);
    for i in 0..70 { say(&h, &format!("g{i:02}"), &format!("Gone text number {i}."), true); }
    for i in 0..70 { h.write("Box:a", "drop", json!(format!("g{i:02}")), "person"); h.pump(); }
    say(&h, "m1", "Dogs chase cats.", true);
    h.write("Vm:http", "link", json!("up"), "person");
    h.pump();
    assert_eq!(inputs(&h), ["Dogs chase cats."], "the text that is there is sent, the asks of the gone ones are not waited for");
    answer(&h);
    assert_eq!(h.get(&body("m1"), "embedded"), json!(true));
    assert!(!h.snapshot().keys().any(|k| k.starts_with("membrane::Embed:ask:")), "the asks of the gone texts are retired too: {:?}", h.snapshot().keys().filter(|k| k.contains("Embed:ask")).count());
    assert_eq!(state(&h), json!("idle"));
}

#[test]
fn a_notes_own_call_refused_because_the_http_peer_was_down_is_not_in_flight_for_ever_the_queue_embeds_the_note() {
    // the second gap on the Lenovo: 451 notes whose own call was refused ("http is not connected") stayed "in flight" for ever, were never asked again, and had no vectors
    let h = seat();
    h.write("Vm:http", "link", json!("gone"), "person");
    h.pump();
    h.set_linked("http", false);
    box_(&h);
    h.write("Box:a", "note", json!(["Memory:n1", "A note about dogs."]), "person");
    h.pump();
    assert_ne!(h.get("Fetch:recall:note:Memory:n1", "refused"), J::Null, "the note's own call was refused: the peer is down");
    assert_eq!(request(&h), J::Null);
    h.set_linked("http", true);
    h.write("Vm:http", "link", json!("up"), "person");
    h.pump();
    assert_eq!(inputs(&h), ["A note about dogs."], "the queue embeds the note whose call was refused");
}

fn lines(tag: &str, n: usize) -> String { (1..=n).map(|i| format!("Text {tag} line {i} ok.")).collect::<Vec<_>>().join(" ") }
/// the link down, a note's own call refused: what waits is the test's, then the link comes up
fn hold_link(h: &Host) { h.write("Vm:http", "link", json!("gone"), "person"); h.pump(); h.set_linked("http", false); }
fn open_link(h: &Host) { h.set_linked("http", true); h.write("Vm:http", "link", json!("up"), "person"); h.pump(); }

#[test]
fn chat_bodies_go_ahead_of_notes_and_terms_and_all_of_them_are_embedded() {
    // the Lenovo (2026-12-26): 730 asks waited, 548 of them recall notes and 180 field terms, ahead of the chat; the order is chat first, then the rest, each oldest first, and NOTHING is skipped
    let h = seat();
    hold_link(&h);
    box_(&h);
    h.write("Box:a", "tsay", json!(["SemText:t1", "A field term."]), "person");
    h.pump();
    std::thread::sleep(Duration::from_millis(5));
    h.write("Box:a", "note", json!(["Memory:n1", "A note about dogs."]), "person");
    h.pump();
    std::thread::sleep(Duration::from_millis(5));
    say(&h, "m1", "Chat one is here.", true);
    std::thread::sleep(Duration::from_millis(5));
    say(&h, "m2", "Chat two is here.", true);
    assert_eq!(request(&h), J::Null, "the link is down: nothing is sent");
    open_link(&h);
    assert_eq!(inputs(&h), ["Chat one is here.", "Chat two is here.", "A field term.", "A note about dogs."], "chat bodies first, then the rest, each oldest first");
    answer(&h);
    assert_eq!(state(&h), json!("idle"));
    for e in [body("m1"), body("m2"), "SemText:t1".to_string(), "Memory:n1".to_string()] { assert_eq!(h.get(&e, "embedded"), json!(true), "{e} is embedded: nothing was skipped"); }
    assert!(!h.snapshot().keys().any(|k| k.starts_with("membrane::Embed:ask:")), "every ask is retired");
    assert_eq!(back(&h, &[vec_eid("m2", 0)]), [json!(vector("Chat two is here."))]);
    assert_eq!(back(&h, &["Vector:of:SemText:t1:s:0".to_string()]), [json!(vector("A field term."))]);
    assert_eq!(back(&h, &["Vector:of:Memory:n1:s:0".to_string()]), [json!(vector("A note about dogs."))]);
}

#[test]
fn several_texts_go_in_one_call_and_each_gets_the_vectors_of_its_own_sentences() {
    let h = seat();
    hold_link(&h);
    box_(&h);
    say(&h, "m1", &lines("a", 2), true);
    say(&h, "m2", &lines("b", 3), true);
    say(&h, "m3", "Only one.", true);
    open_link(&h);
    let n = seq(&h);
    assert_eq!(inputs(&h).len(), 6, "2 + 3 + 1 sentences, three texts, ONE request: {:?}", inputs(&h));
    answer(&h);
    assert_eq!(seq(&h), n, "no second request");
    assert_eq!(state(&h), json!("idle"));
    for (id, t) in [("m1", lines("a", 2)), ("m2", lines("b", 3)), ("m3", "Only one.".to_string())] {
        assert_eq!(h.get(&body(id), "embedded"), json!(true), "{id}");
        let mut st = 0usize;
        for l in t.split(". ").map(|x| if x.ends_with('.') { x.to_string() } else { format!("{x}.") }) { assert_eq!(back(&h, &[vec_eid(id, st)]), [json!(vector(&l))], "{id} at {st}"); st += l.len() + 1; }
    }
}

#[test]
fn a_batch_holds_at_most_64_sentences_in_text_order_and_the_text_that_does_not_fit_waits() {
    let h = seat();
    hold_link(&h);
    box_(&h);
    say(&h, "m1", &lines("a", 30), true);
    say(&h, "m2", &lines("b", 30), true);
    say(&h, "m3", &lines("c", 30), true);
    open_link(&h);
    assert_eq!(inputs(&h).len(), 60, "two texts of 30 fit, the third would make 90");
    assert_eq!(inputs(&h)[30], "Text b line 1 ok.");
    answer(&h);
    assert_eq!(inputs(&h).len(), 30, "the third goes next");
    assert_eq!(h.get(&body("m3"), "embedded"), J::Null);
    answer(&h);
    assert_eq!(h.get(&body("m3"), "embedded"), json!(true));
    assert_eq!(h.get(&body("m2"), "embedded"), json!(true));
}

#[test]
fn a_short_answer_to_a_batch_settles_no_text_wrong_and_the_retry_embeds_them_all() {
    let h = seat();
    hold_link(&h);
    box_(&h);
    say(&h, "m1", "First text here.", true);
    say(&h, "m2", "Second text here.", true);
    open_link(&h);
    let r = request(&h);
    receipt(&h, &r["id"], json!({"id": r["id"], "status": "ok", "rc": 0, "head": "HTTP/1.1 200 OK", "http_status": 200, "headers": {}, "body": "{\"embeddings\":[[1,2,3]]}"}));
    assert_eq!(state(&h), json!("stuck"));
    assert!(h.get(Q, "reason").as_str().unwrap().contains("wrong answer"));
    assert_eq!(h.get(&body("m1"), "embedded"), J::Null, "no text is settled by a short answer");
    assert_eq!(h.get(&body("m2"), "embedded"), J::Null);
    assert_eq!(h.get(&vec_eid("m1", 0), "of"), J::Null);
    h.born("Doorbell:chat", "Doorbell", props(json!({"at": 1796000000.5})), "person");
    h.pump();
    assert_eq!(inputs(&h), ["First text here.", "Second text here."]);
    answer(&h);
    assert_eq!(h.get(&body("m1"), "embedded"), json!(true));
    assert_eq!(h.get(&body("m2"), "embedded"), json!(true));
    assert_eq!(back(&h, &[vec_eid("m2", 0)]), [json!(vector("Second text here."))]);
}

#[test]
fn a_recall_query_note_is_embedded_ahead_of_the_chat_bodies_waiting() {
    // the operator (2026-12-26): the query note is needed within the turn, a body is backfill: with 70 bodies waiting the note's vector is in the FIRST request, and no body is dropped
    let h = seat();
    hold_link(&h);
    box_(&h);
    for i in 0..70 { say(&h, &format!("c{i:02}"), &format!("Body number {i} waits."), true); }
    std::thread::sleep(Duration::from_millis(5));
    h.write("Box:a", "note", json!(["Memory:rq-t1", "What did we say about dogs?"]), "person");
    h.pump();
    open_link(&h);
    let first = inputs(&h);
    assert_eq!(first.len(), 8, "at most 8 texts in a request");
    assert_eq!(first[0], "What did we say about dogs?", "the query note goes first although it is the newest ask");
    assert_eq!(first[1], "Body number 0 waits.");
    assert!(!first.contains(&"Body number 69 waits.".to_string()), "the last bodies wait for the next request");
    answer(&h);
    assert_eq!(h.get("Memory:rq-t1", "embedded"), json!(true));
    for _ in 0..12 { if request(&h) != J::Null { answer(&h); } }
    assert_eq!(state(&h), json!("idle"));
    assert_eq!(h.get(&body("c69"), "embedded"), json!(true), "nothing was dropped");
}

#[test]
fn a_request_holds_at_most_64_sentences_and_the_rest_follows() {
    let h = seat();
    box_(&h);
    say(&h, "m1", &sentences(70), true);
    assert_eq!(inputs(&h).len(), 64);
    answer(&h);
    assert_eq!(inputs(&h).len(), 6, "the 6 left go in the next request");
    assert_eq!(inputs(&h)[0], "Sentence number 65 is here.");
    answer(&h);
    assert_eq!(h.get(&body("m1"), "embedded"), json!(true));
    assert_ne!(h.get(&vec_eid("m1", 0), "of"), J::Null);
}

#[test]
fn a_pass_is_256_sentences_the_cache_lives_for_a_pass_and_holds_at_most_64() {
    let h = seat();
    box_(&h);
    say(&h, "m1", &sentences(300), true);
    for _ in 0..3 { assert_eq!(inputs(&h).len(), 64); answer(&h); }
    assert_eq!(h.get(Q, "pass_n"), json!(192));
    assert_eq!(h.get(Q, "cache").as_array().unwrap().len(), 64, "never more than 64 entries");
    assert_eq!(inputs(&h).len(), 64);
    answer(&h);
    assert_eq!(h.get(Q, "pass_n"), json!(0), "256 sentences end the pass");
    assert_eq!(h.get(Q, "cache"), json!([]), "and the cache with it");
    assert_eq!(inputs(&h).len(), 44, "the next pass follows at once");
}

#[test]
fn a_sentence_said_twice_in_a_pass_makes_no_second_request() {
    let h = seat();
    box_(&h);
    say(&h, "m1", "The same words twice.", true);
    answer(&h);
    let first = seq(&h);
    say(&h, "m2", "The same words twice.", true);
    assert_eq!(seq(&h), first, "no new request: the cache had it");
    assert_eq!(request(&h), J::Null);
    assert_eq!(back(&h, &[vec_eid("m2", 0)]), [json!(vector("The same words twice."))]);
    assert_eq!(h.get(&body("m2"), "embedded"), json!(true));
}

fn assert_stuck(h: &Host, needle: &str) -> String {
    assert_eq!(state(h), json!("stuck"));
    let why = h.get(Q, "reason").as_str().unwrap().to_string();
    assert!(why.contains(needle), "{why}");
    assert!(h.get(Q, "line").as_str().unwrap().contains(needle));
    assert_eq!(h.get(&vec_eid("m1", 0), "of"), J::Null, "the sentence stays pending");
    why
}

#[test]
fn a_model_server_that_is_not_running_is_a_visible_state_and_a_retry_waits_for_the_next_chat_event() {
    let h = seat();
    box_(&h);
    say(&h, "m1", "Nobody answers this.", true);
    let first = request(&h)["id"].clone();
    let n = seq(&h);
    receipt(&h, &first, json!({"id": first, "status": "error", "rc": 1, "head": "connect 127.0.0.1:9: Connection refused"}));
    assert_stuck(&h, "did not answer");
    h.pump();
    assert_eq!(seq(&h), n, "no hot loop: nothing is sent again by itself");
    assert_eq!(request(&h), J::Null);
    // the next chat event (the chat's doorbell: a message posted, or the reactor's mark or message) is the next quiet moment: the queue tries again
    h.born("Doorbell:chat", "Doorbell", props(json!({"at": 1796000000.5})), "person");
    h.pump();
    let again = request(&h)["id"].clone();
    assert!(again != J::Null && again != first, "a new request went out at the chat event: {again}");
    assert_eq!(seq(&h), json!(n.as_i64().unwrap() + 1));
    answer(&h);
    assert_eq!(state(&h), json!("idle"));
    assert_eq!(h.get(Q, "reason"), J::Null, "the reason is cleared with the success");
    assert_ne!(h.get(&vec_eid("m1", 0), "of"), J::Null);
}

#[test]
fn a_model_that_is_not_installed_says_so_and_how_to_install_it() {
    let h = seat();
    box_(&h);
    say(&h, "m1", "No such model here.", true);
    let id = request(&h)["id"].clone();
    receipt(&h, &id, json!({"id": id, "status": "ok", "rc": 0, "head": "HTTP/1.1 404 Not Found", "http_status": 404, "headers": {}, "body": "{\"error\":\"model \\\"mxbai-embed-large\\\" not found, try pulling it first\"}"}));
    let why = assert_stuck(&h, "not found");
    assert!(why.contains("ollama pull mxbai-embed-large"), "{why}");
}

#[test]
fn a_wrong_answer_and_a_timeout_are_visible_states_too() {
    let h = seat();
    box_(&h);
    say(&h, "m1", "One. Two.", true);
    let id = request(&h)["id"].clone();
    receipt(&h, &id, json!({"id": id, "status": "ok", "rc": 0, "head": "HTTP/1.1 200 OK", "http_status": 200, "headers": {}, "body": "{\"embeddings\":[[1,2,3]]}"}));
    assert_stuck(&h, "wrong answer");
    let h = seat();
    box_(&h);
    say(&h, "m1", "One.", true);
    let id = request(&h)["id"].clone();
    receipt(&h, &id, json!({"id": id, "status": "error", "rc": 1, "head": "read: timed out"}));
    assert_stuck(&h, "timed out");
}

#[test]
fn a_seat_with_no_embedding_model_is_stuck_in_plain_words_and_sends_nothing() {
    let h = open(None, false);
    let r = repo();
    for (i, n) in common::seat_packs(&r, &[], &["mood"]).iter().enumerate() { h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), i == 0).unwrap(); }
    h.load_pack("embmaker", MAKER).unwrap();
    h.rebuild();
    start(&h, &[]);
    box_(&h);
    say(&h, "m1", "Nobody names a model.", true);
    assert_eq!(request(&h), J::Null);
    assert_eq!(state(&h), json!("stuck"));
    assert!(h.get(Q, "reason").as_str().unwrap().contains("embed_model"));
}

#[test]
fn the_settings_row_shows_the_queue_line_and_is_read_only() {
    let h = seat();
    box_(&h);
    let row = "Setting:import.embeddings";
    assert_eq!(h.get(row, "group"), json!("import"));
    assert_eq!(h.get(row, "label"), json!("Sentence vectors"));
    assert_eq!(h.get(row, "kind"), json!("readonly"));
    say(&h, "m1", "Nobody answers this.", true);
    let id = request(&h)["id"].clone();
    receipt(&h, &id, json!({"id": id, "status": "error", "rc": 1, "head": "connect 127.0.0.1:9: Connection refused"}));
    assert_eq!(h.get(row, "current"), h.get(Q, "line"), "the row is the queue's own sentence");
    assert!(h.get(row, "current").as_str().unwrap().contains("did not answer"));
}

// ---- end to end: the Fetch driver against a tiny model server, the backlog of a store, the replay ---------------------------------------------------------
struct Fake { port: u16, seen: Arc<Mutex<Vec<J>>> }
fn fake() -> Fake {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let seen: Arc<Mutex<Vec<J>>> = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let mut s = s;
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut first = String::new();
            r.read_line(&mut first).unwrap_or(0);
            let mut len = 0usize;
            loop {
                let mut l = String::new();
                if r.read_line(&mut l).unwrap_or(0) == 0 || l == "\r\n" { break; }
                if let Some(v) = l.to_ascii_lowercase().strip_prefix("content-length:") { len = v.trim().parse().unwrap_or(0); }
            }
            let mut b = vec![0u8; len];
            let _ = r.read_exact(&mut b);
            let body: J = serde_json::from_slice(&b).unwrap_or(J::Null);
            let embeddings: Vec<Vec<f64>> = body["input"].as_array().map(|a| a.iter().map(|t| vector(t.as_str().unwrap_or(""))).collect()).unwrap_or_default();
            s2.lock().unwrap().push(json!({"path": first.split_whitespace().nth(1).unwrap_or(""), "body": body}));
            let text = json!({"model": "m", "embeddings": embeddings}).to_string();
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
            let _ = s.flush();
        }
    });
    Fake { port, seen }
}
fn until(what: &str, mut f: impl FnMut() -> bool, h: &Host) {
    let t = Instant::now();
    while !f() { assert!(t.elapsed() < Duration::from_secs(60), "timed out waiting for {what}"); h.pump(); std::thread::sleep(Duration::from_millis(25)); }
}
fn tmp(tag: &str) -> PathBuf {
    let n = common::unique();
    let d = std::env::temp_dir().join(format!("embed-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn through_the_fetch_driver_the_request_is_the_ollama_call_and_the_vectors_arrive() {
    let srv = fake();
    let dir = tmp("e2e");
    let file = dir.join("seat.sqlite");
    let h = open(Some(file.to_str().unwrap()), true);
    load(&h, "");
    let mut f = Map::new();
    f.insert("seat_backend".into(), json!(format!("http://127.0.0.1:{}", srv.port)));
    boot_started(&h, &f, true);
    h.born("Vm:http", "Vm", props(json!({"kind": "peer", "link": "up"})), "person");
    h.pump();
    box_(&h);
    say(&h, "m1", "Dogs chase cats. Cats climb trees.", true);
    until("the vectors", || h.get(&vec_eid("m1", 17), "v") != J::Null, &h);
    assert_eq!(back(&h, &[vec_eid("m1", 0)]), [json!(vector("Dogs chase cats."))]);
    let seen = srv.seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0]["path"], json!("/api/embed"));
    assert_eq!(seen[0]["body"]["model"], json!("mxbai-embed-large"));
    assert_eq!(seen[0]["body"]["input"], json!(["Dogs chase cats.", "Cats climb trees."]));
    assert_eq!(h.get(Q, "state"), json!("idle"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_backlog_of_the_store_is_embedded_oldest_first_once_the_seat_starts() {
    let srv = fake();
    let dir = tmp("backlog");
    let file = dir.join("seat.sqlite");
    {
        // an earlier run (the imported history, a store from before the sentence vectors): bodies nobody asked for
        let h = open(Some(file.to_str().unwrap()), false);
        load_skip(&h, "", &["embed"]);
        start(&h, &[]);
        box_(&h);
        say(&h, "1000-00000001", "Oldest message.", false);
        say(&h, "2000-00000002", "Middle message.", false);
        say(&h, "3000-00000003", "Newest message.", false);
        h.pump();
    }
    let h = open(Some(file.to_str().unwrap()), true);
    load(&h, "");
    h.load_stored_entities();
    let mut f = Map::new();
    f.insert("seat_backend".into(), json!(format!("http://127.0.0.1:{}", srv.port)));
    boot_started(&h, &f, true);
    h.born("Vm:http", "Vm", props(json!({"kind": "peer", "link": "up"})), "person");
    until("the whole backlog", || h.get(&vec_eid("3000-00000003", 0), "v") != J::Null, &h);
    let seen = srv.seen.lock().unwrap().clone();
    let order: Vec<String> = seen.iter().flat_map(|s| s["body"]["input"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect::<Vec<_>>()).collect();
    // oldest first (the field moves its entities in text order as the vectors land: packs/field.c1f)
    assert_eq!(order, ["Oldest message.", "Middle message.", "Newest message."], "oldest first (the texts ride in the calls in text order)");
    for id in ["1000-00000001", "2000-00000002", "3000-00000003"] { assert_eq!(h.get(&body(id), "embedded"), json!(true), "{id}"); }
    until("the progress", || h.get(Q, "line").as_str().map_or(false, |l| l.starts_with("3 of 3 texts have sentence vectors")), &h);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_queue_the_last_run_left_with_a_landed_request_and_a_hold_goes_on_after_a_restart() {
    // the Lenovo (2026-12-26): the stored queue said `inflight` embed:125 of a run long gone, `landed` the same id, `hold` of that run, `seq` 125, `asked` counting 1000 and more, and 960 asks waiting (chat texts and recall notes): no request went out for a day
    let srv = fake();
    let dir = tmp("stuck");
    let file = dir.join("seat.sqlite");
    {
        let h = open(Some(file.to_str().unwrap()), false);
        load(&h, "");
        start(&h, &[]);
        hold_link(&h);
        box_(&h);
        for i in 0..70 { say(&h, &format!("c{i:02}"), &format!("Stored text number {i}."), true); }
        for i in 0..10 { h.write("Box:a", "note", json!([format!("Memory:rq-s{i}"), format!("Stored query {i}.")]), "person"); h.pump(); }
        let old = json!({"id": "embed:125", "run": 1798216451.97, "eid": body("c00"), "upto": 3, "url": "http://127.0.0.1:9/api/embed", "model": "mxbai-embed-large", "n": 3, "hit": [], "unc": [{"eid": body("c00"), "start": 0, "veid": vec_eid("c00", 0), "text": "Stored text number 0.", "r": 0}]});
        for (k, v) in [("inflight", old), ("landed", json!("embed:125")), ("hold", json!("1798216451.97/1798217514.72/364")), ("seq", json!(125)), ("made", json!(84)), ("pass_n", json!(15)), ("asked", json!(1093))] { h.write(Q, k, v, "person"); }
        h.pump();
    }
    let h = open(Some(file.to_str().unwrap()), true);
    load(&h, "");
    h.load_stored_entities();
    let mut f = Map::new();
    f.insert("seat_backend".into(), json!(format!("http://127.0.0.1:{}", srv.port)));
    boot_started(&h, &f, true);
    h.born("Vm:http", "Vm", props(json!({"kind": "peer", "link": "up"})), "person");
    until("the stored asks are embedded", || h.get(&vec_eid("c69", 0), "v") != J::Null && h.get(&vec_eid("c00", 0), "v") != J::Null, &h);
    until("the queue is idle", || h.get(Q, "state") == json!("idle"), &h);
    assert!(h.get(Q, "seq").as_i64().unwrap() > 125, "new requests went out: {}", h.get(Q, "seq"));
    assert_eq!(h.get(Q, "reason"), J::Null);
    assert!(!h.get(Q, "refused").to_string().contains("asked"), "no write of `asked` was refused (two asks in one round used to write it twice): {}", h.get(Q, "refused"));
    let line = h.get(Q, "line").as_str().unwrap().to_string();
    let total: usize = line.split(" of ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
    assert!(total < 200, "the stored count of asks does not inflate the total: {line}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_thousand_waiting_asks_do_not_stop_the_queue_the_line_is_read_in_a_bounded_number_of_steps() {
    // the Lenovo (2026-12-26): 1006 asks waiting (recall notes, field terms, notes): `ask_rows` read them all in ONE evaluation and went past the step budget (100,000 steps: an Error), so the queue knew no text and sent nothing for a day
    let h = seat();
    hold_link(&h);
    box_(&h);
    for i in 0..1100 {
        let (key, of) = if i % 3 == 0 { (format!("FieldTerm:g{i}"), format!("FieldTerm:g{i}")) } else { (format!("Memory:rq-g{i}"), format!("Memory:rq-g{i}")) };
        h.born(&format!("membrane::Embed:ask:{key}"), "EmbedAsk", props(json!({"of": of, "state": "pending", "at": 1.0 + i as f64, "parents": ["cls:embed", "cls:embedask"]})), "person");
    }
    h.pump();
    say(&h, "m1", "A real message.", true);
    open_link(&h);
    assert_eq!(inputs(&h), ["A real message."], "{}", h.get(Q, "ask_rows").to_string().chars().take(200).collect::<String>());
    answer(&h);
    assert_eq!(h.get(&body("m1"), "embedded"), json!(true));
}

#[test]
fn asks_of_texts_that_were_never_stored_are_let_go_and_do_not_hold_the_queue() {
    // the Lenovo (2026-12-26): 779 asks named recall notes `Memory:rq-...` that have no row at all (not retired: never there after a restart); the oldest of them was "not known" for ever and the queue waited for it
    let h = seat();
    hold_link(&h);
    box_(&h);
    for i in 0..5 {
        h.born(&format!("membrane::Embed:ask:Memory:rq-ghost{i}"), "EmbedAsk", props(json!({"of": format!("Memory:rq-ghost{i}"), "state": "pending", "at": 1.0 + i as f64, "parents": ["cls:embed", "cls:embedask"]})), "person");
        h.born(&format!("membrane::Embed:ask:FieldTerm:ghost{i}"), "EmbedAsk", props(json!({"of": format!("FieldTerm:ghost{i}"), "state": "pending", "at": 10.0 + i as f64, "parents": ["cls:embed", "cls:embedask"]})), "person");
    }
    h.pump();
    say(&h, "m1", "A real message.", true);
    open_link(&h);
    assert_eq!(inputs(&h), ["A real message."], "the asks of texts that are not there do not hold the text that is");
    answer(&h);
    assert_eq!(h.get(&body("m1"), "embedded"), json!(true));
    assert!(!h.snapshot().keys().any(|k| k.starts_with("membrane::Embed:ask:")), "the asks of the missing texts are retired: {:?}", h.snapshot().keys().filter(|k| k.contains("Embed:ask")).count());
    assert_eq!(state(&h), json!("idle"));
}

#[test]
fn asks_whose_notes_were_dropped_in_an_earlier_run_do_not_hold_the_texts_behind_them() {
    // the Lenovo (2026-12-26), the exact shape: the first asks (oldest) name recall notes that have NO row in the store (dropped in an earlier run); after a restart their text is not known and the queue's batch ended at the first of them for ever
    let srv = fake();
    let dir = tmp("ghosts");
    let file = dir.join("seat.sqlite");
    {
        let h = open(Some(file.to_str().unwrap()), false);
        load(&h, "");
        start(&h, &[]);
        hold_link(&h);
        box_(&h);
        for i in 0..6 { h.write("Box:a", "note", json!([format!("Memory:rq-d{i}"), format!("Dropped query {i}.")]), "person"); h.pump(); }
        std::thread::sleep(Duration::from_millis(5));
        for i in 0..3 { say(&h, &format!("c{i}"), &format!("Kept text number {i}."), true); }
        for i in 0..6 { h.write(&format!("Memory:rq-d{i}"), "retire", json!(true), "person"); h.pump(); }
    }
    let h = open(Some(file.to_str().unwrap()), true);
    load(&h, "");
    h.load_stored_entities();
    let mut f = Map::new();
    f.insert("seat_backend".into(), json!(format!("http://127.0.0.1:{}", srv.port)));
    boot_started(&h, &f, true);
    h.born("Vm:http", "Vm", props(json!({"kind": "peer", "link": "up"})), "person");
    until("the kept texts are embedded", || h.get(&vec_eid("c2", 0), "v") != J::Null, &h);
    until("the asks of the dropped notes are retired", || !h.snapshot().keys().any(|k| k.starts_with("membrane::Embed:ask:Memory:rq-d")), &h);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_stored_head_of_asks_whose_texts_are_not_there_is_retired_at_the_start_and_the_later_asks_go_out() {
    // the Lenovo (2026-12-26): after a restart the oldest asks name recall notes the store does not hold; `gone` is non-empty when the queue is made and never changes, so its setter never fired and the batch stayed empty
    let srv = fake();
    let dir = tmp("stored-ghosts");
    let file = dir.join("seat.sqlite");
    {
        let h = open(Some(file.to_str().unwrap()), false);
        load(&h, "");
        start(&h, &[]);
        hold_link(&h);
        box_(&h);
        for i in 0..80 {
            h.born(&format!("membrane::Embed:ask:Memory:rq-membrane--Chat-main-{i}-0"), "EmbedAsk", props(json!({"of": format!("Memory:rq-membrane--Chat-main-{i}-0"), "state": "pending", "at": 1.0 + i as f64, "parents": ["cls:embed", "cls:embedask"]})), "person");
        }
        h.pump();
        for i in 0..3 { say(&h, &format!("c{i}"), &format!("Kept text number {i}."), true); }
    }
    let h = open(Some(file.to_str().unwrap()), true);
    load(&h, "");
    h.load_stored_entities();
    let mut f = Map::new();
    f.insert("seat_backend".into(), json!(format!("http://127.0.0.1:{}", srv.port)));
    boot_started(&h, &f, true);
    h.born("Vm:http", "Vm", props(json!({"kind": "peer", "link": "up"})), "person");
    until("the kept texts are embedded", || h.get(&vec_eid("c2", 0), "v") != J::Null, &h);
    until("the ghost asks are retired", || !h.snapshot().keys().any(|k| k.starts_with("membrane::Embed:ask:Memory:rq-")), &h);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_failed_request_with_many_asks_waiting_leaves_the_engine_quiet_and_the_queue_goes_on_when_the_server_answers() {
    // the Lenovo (2026-12-26): after a failed request (the server answered no status) with 800 asks waiting the seat spun on one thread, never answered its door and grew to 3 GB
    let h = seat();
    hold_link(&h);
    box_(&h);
    for i in 0..150 { say(&h, &format!("c{i:03}"), &format!("Waiting text number {i}."), true); }
    for i in 0..300 {
        h.born(&format!("membrane::Embed:ask:Memory:rq-membrane--Chat-main-{i}-0"), "EmbedAsk", props(json!({"of": format!("Memory:rq-membrane--Chat-main-{i}-0"), "state": "pending", "at": 1.0 + i as f64, "parents": ["cls:embed", "cls:embedask"]})), "person");
    }
    h.pump();
    open_link(&h);
    let r = request(&h);
    assert_ne!(r, J::Null);
    receipt(&h, &r["id"], json!({"id": r["id"], "status": "ok", "rc": 0, "head": "HTTP/1.1 200 OK", "headers": {}, "body": ""}));
    assert_eq!(state(&h), json!("stuck"));
    let n = seq(&h);
    let before = h.get(Q, "refused");
    let t = Instant::now();
    for _ in 0..20 { h.pump(); }
    assert!(t.elapsed() < Duration::from_secs(5), "20 pumps of a failed queue took {:?}", t.elapsed());
    assert_eq!(seq(&h), n, "nothing is sent while held");
    assert_eq!(h.get(Q, "refused"), before, "the queue writes nothing by itself");
    // the model server answers again: the next chat event sends again
    h.born("Doorbell:chat", "Doorbell", props(json!({"at": 1796000000.5})), "person");
    h.pump();
    let again = request(&h);
    assert_ne!(again, J::Null, "the queue went on");
    answer(&h);
    assert_ne!(h.get(&vec_eid("c000", 0), "of"), J::Null, "the first waiting text has its vector");
}

const STURN: &str = "membrane::Chat:session:s1:message:t9:turn";


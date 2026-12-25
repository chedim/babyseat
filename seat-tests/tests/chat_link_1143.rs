//! A message is delivered by attaching it to the chat (its `members`), and taken out by detaching it (docs/entity-api.md rule 12): there is no `post`.
mod common;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn host() -> Host {
    let store = std::env::temp_dir().join(format!("chat-link-{}-{}.sqlite3", std::process::id(), common::unique()));
    let h = Host::open(Options::new(Some(store.to_string_lossy().to_string()))).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    h.load_app(&root.join("membrane/packs/boot.c1f"), true).unwrap();
    for n in ["door", "semtext", "chat"] { h.load_pack(n, &std::fs::read_to_string(root.join(format!("membrane/packs/{n}.c1f"))).unwrap()).unwrap(); }
    h.rebuild();
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main"})), "person");
    h.pump();
    h
}
const A: &str = "membrane::Chat:main:message:100-r1";
const B: &str = "membrane::Chat:main:message:200-r2";
fn make(h: &Host, id: &str, text: &str, at: f64) { h.born(id, "ChatMessage", props(json!({"text": text, "at": at, "sent_by": "reactor", "via": "reactor"})), "person"); h.pump(); }
fn members(h: &Host, ids: &[&str]) { h.write("membrane::Chat:main", "members", json!(ids), "person"); h.pump(); }

#[test]
fn attaching_a_message_delivers_it_and_detaching_takes_it_out_of_the_list() {
    let h = host();
    make(&h, A, "first", 10.0);
    assert!(!h.exists("membrane::Chat:main:time:100-r1:main"), "a message that is only made is in no list: creating does nothing else");
    assert_eq!(h.get("membrane::Chat:main", "last"), J::Null);
    members(&h, &[A]);
    assert!(h.exists(&format!("{A}:body")), "its words are a body the mentions read");
    assert!(h.exists("membrane::Chat:main:time:100-r1:main"), "it has its time row");
    assert_eq!(h.get("membrane::Chat:main", "last"), json!(A));
    assert_eq!(h.get("membrane::Chat:main", "last_reply_at"), json!(10.0), "a reply of the reactor stamps the chat");
    make(&h, B, "second", 20.0);
    members(&h, &[A, B]);
    assert_eq!(h.get("membrane::Chat:main", "last"), json!(B));
    assert_eq!(h.get(B, "prev"), json!(A));
    assert_eq!(h.get(A, "next"), json!(B));
    members(&h, &[A]);
    assert_eq!(h.get("membrane::Chat:main", "last"), json!(A), "the last moves back");
    assert_eq!(h.get(A, "next"), J::Null, "the neighbour lets go");
    assert!(!h.exists("membrane::Chat:main:time:200-r2:main"), "its time row goes");
    assert!(h.exists(B), "the entity itself stays");
}

#[test]
fn a_message_attached_twice_is_delivered_once() {
    let h = host();
    make(&h, A, "first", 10.0);
    members(&h, &[A]);
    members(&h, &[A, A]);
    assert_eq!(h.get("membrane::Chat:main", "last"), json!(A));
    assert_eq!(h.get(A, "prev"), J::Null, "it is not its own predecessor");
}

#[test]
fn two_messages_attached_in_one_write_are_chained_in_order_and_the_last_is_the_second() {
    let h = host();
    const C: &str = "membrane::Chat:main:message:300-r3";
    make(&h, A, "first", 10.0);
    make(&h, B, "second", 20.0);
    make(&h, C, "third", 30.0);
    members(&h, &[A]);
    members(&h, &[A, B, C]);
    assert_eq!(h.get("membrane::Chat:main", "last"), json!(C), "the last of the new ids is the chat's last");
    assert_eq!(h.get(B, "prev"), json!(A));
    assert_eq!(h.get(A, "next"), json!(B));
    assert_eq!(h.get(C, "prev"), json!(B));
    assert_eq!(h.get(B, "next"), json!(C));
    assert_eq!(h.get("membrane::Chat:main", "refused"), J::Null, "no write of the setter is refused: {}", h.get("membrane::Chat:main", "refused"));
}

#[test]
fn a_person_message_already_linked_by_the_intake_is_not_linked_again_when_the_model_lists_it() {
    let h = host();
    const P: &str = "membrane::Chat:main:message:150-00000075";
    make(&h, A, "first", 10.0);
    members(&h, &[A]);
    // the intake of a person's message links it by itself: `prev` the chat's last, the chat's `last` it, and it is in no `members` list
    h.born(P, "ChatMessage", props(json!({"text": "boop?", "at": 15.0, "via": "chat"})), "person");
    h.write(P, "prev", json!(A), "person");
    h.write(A, "next", json!(P), "person");
    h.write("membrane::Chat:main", "last", json!(P), "person");
    h.pump();
    make(&h, B, "answer", 20.0);
    // the model lists the ids already in the chat and the new one: the person's message is among them
    members(&h, &[A, P, B]);
    assert_eq!(h.get(P, "prev"), json!(A), "the person's message is not its own predecessor");
    assert_eq!(h.get(P, "next"), json!(B), "the answer follows it");
    assert_eq!(h.get(B, "prev"), json!(P));
    assert_eq!(h.get("membrane::Chat:main", "last"), json!(B));
}

#[test]
fn the_page_window_is_in_message_id_order_not_at_order() {
    // a reply made in a round that STARTED before the person's message arrived has the older `at`, but its id is later: it is shown below the message
    let h = host();
    let (q, a1, p, r) = ("membrane::Chat:main:message:100-00000001", "membrane::Chat:main:message:150-r1", "membrane::Chat:main:message:200-00000075", "membrane::Chat:main:message:300-r2");
    h.born(q, "Chat", props(json!({"text": "hi", "at": 10.0, "via": "chat"})), "person");
    h.born(a1, "Chat", props(json!({"text": "hello", "at": 12.0, "sent_by": "reactor", "via": "reactor"})), "person");
    h.born(p, "Chat", props(json!({"text": "boop?", "at": 20.0, "via": "chat"})), "person");
    h.born(r, "Chat", props(json!({"text": "Boop!", "at": 15.0, "sent_by": "reactor", "via": "reactor"})), "person");
    h.born("membrane::ChatView:main", "ChatView", props(json!({"n": 20})), "person");
    h.pump();
    // the window: the last two runs, newest first: (reply) then (the person's message); the earlier exchange is out
    let refs = |v: J| -> J { J::Array(v.as_array().unwrap().iter().map(|x| x["$ref"].clone()).collect()) };
    assert_eq!(refs(h.get("membrane::ChatView:main", "msgs")), json!([r, p, a1, q]), "newest first by id");
    assert_eq!(refs(h.get("membrane::ChatView:main", "window")), json!([r, p]), "the last two runs");
    let rows = h.get("membrane::ChatView:main", "rows");
    let texts: Vec<_> = rows.as_array().unwrap().iter().map(|x| format!("{}{}", x["text"].as_str().unwrap_or(""), x["response"].as_str().unwrap_or(""))).collect();
    assert_eq!(texts, vec!["boop?", "Boop!"], "oldest first: the message, then its reply");
}

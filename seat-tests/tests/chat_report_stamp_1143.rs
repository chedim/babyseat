//! A reply is stamped with the time its ask was made (`since`). One the chat cannot post is REFUSED with a reason that holds the reply and the messages that came after it, so the default watcher sees the whole chain (operator, 2026-12-28).
mod common;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn host() -> Host {
    let store = std::env::temp_dir().join(format!("stamp-{}-{}.sqlite3", std::process::id(), common::unique()));
    let h = Host::open(Options::new(Some(store.to_string_lossy().to_string()))).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    h.load_app(&root.join("membrane/packs/boot.c1f"), true).unwrap();
    for n in ["door", "semtext", "chat", "fetch", "router", "settings", "speak"] { h.load_pack(n, &std::fs::read_to_string(root.join(format!("membrane/packs/{n}.c1f"))).unwrap()).unwrap(); }
    h.rebuild();
    cliffvm::host::boot_started(&h, &props(json!({"speech_ns": "membrane"})), true);
    h.pump();
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main"})), "person");
    h.pump();
    h
}
const P: &str = "membrane::Chat:main:message:050-00000001";
const CHAT: &str = "membrane::Chat:main";
fn person(h: &Host, at: f64) {
    h.born(P, "ChatMessage", props(json!({"text": "boop", "at": at, "sent_by": "", "via": "web"})), "person");
    h.pump();
    // what the door's intake writes for a person's message: it waits, and it is the last person's
    h.write(CHAT, "waiting", json!([P]), "person");
    h.write(CHAT, "last_person", json!(P), "person");
    h.pump();
}

fn refused(h: &Host) -> String { h.get(CHAT, "refused").as_str().unwrap_or("").to_string() }
const L1: &str = "membrane::ChatRefusal:100-r1";
const L2: &str = "membrane::ChatRefusal:101-r2";

#[test]
fn a_reply_with_no_since_is_refused_and_the_link_holds_the_reply_and_what_waits() {
    let h = host();
    person(&h, 10.0);
    h.write(CHAT, "report", json!({"id": "100-r1", "text": "my whole answer"}), "person");
    for _ in 0..4 { h.pump(); }
    assert!(!h.exists("membrane::Chat:main:message:100-r1"));
    let r = refused(&h);
    assert!(r.contains("since") && r.contains(L1), "the reason names the missing since and the link: {r}");
    assert!(!r.contains("my whole answer"), "the reason is short, the link holds the words: {r}");
    assert_eq!(h.get(L1, "text"), json!("my whole answer"));
    assert_eq!(h.get(L1, "waiting"), json!([P]));
    assert_eq!(h.get(CHAT, "last_refusal"), json!(L1));
}

#[test]
fn a_reply_older_than_a_follow_up_is_refused_and_the_links_form_a_chain() {
    let h = host();
    person(&h, 10.0);
    h.write(CHAT, "report", json!({"id": "100-r1", "text": "first", "since": 5.0}), "person");
    for _ in 0..4 { h.pump(); }
    assert!(!h.exists("membrane::Chat:main:message:100-r1"));
    assert!(refused(&h).contains("since 5") && refused(&h).contains(L1), "{}", refused(&h));
    assert_eq!(h.get(L1, "waiting"), json!([P]), "the link names the message that came after");
    assert_eq!(h.get(L1, "prev"), J::Null);
    h.write(CHAT, "report", json!({"id": "101-r2", "text": "second", "since": 6.0}), "person");
    for _ in 0..4 { h.pump(); }
    assert_eq!(h.get(L2, "prev"), json!(L1), "the second link points at the first");
    assert_eq!(h.get(CHAT, "last_refusal"), json!(L2));
    let s = h.get(L2, "summary").as_str().unwrap_or("").to_string();
    assert!(s.contains("second") && s.contains("first"), "the summary of a link tells its reply and the one before: {s}");
}

#[test]
fn a_reply_asked_after_the_message_is_posted_stamped_with_its_since() {
    let h = host();
    person(&h, 10.0);
    h.write(CHAT, "report", json!({"id": "100-r1", "text": "boop back", "since": 12.0}), "person");
    for _ in 0..4 { h.pump(); }
    let m = "membrane::Chat:main:message:100-r1";
    assert!(h.exists(m));
    assert_eq!(h.get(m, "at"), json!(12.0));
    assert_eq!(refused(&h), "");
}

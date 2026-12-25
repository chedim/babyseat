//! Memo speaks (#1143, docs/voice-presence.md 12c): a reply the reactor makes and the chat attaches becomes one `<speech ns>::Say:<message id>` (here the namespace is the fact `speech_ns`, `membrane`, so the host can read it) with the reply's words and the voice named by
//! `Setting:voice.speak`; with that row empty (the default) nothing is made. A person's message makes none. Functional: no peer is joined, only what the seat writes is read.
mod common;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn host() -> Host {
    let store = std::env::temp_dir().join(format!("speak-{}-{}.sqlite3", std::process::id(), common::unique()));
    let h = Host::open(Options::new(Some(store.to_string_lossy().to_string()))).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    h.load_app(&root.join("membrane/packs/boot.c1f"), true).unwrap();
    for n in ["door", "semtext", "chat", "fetch", "router", "settings", "speak"] { h.load_pack(n, &std::fs::read_to_string(root.join(format!("membrane/packs/{n}.c1f"))).unwrap()).unwrap(); }
    h.rebuild();
    // the seat's start: the settings rows are seeded, and the fact `speech_ns` names a namespace this host can see (a real peer's namespace is a link: the peer's own tests read it)
    cliffvm::host::boot_started(&h, &props(json!({"speech_ns": "membrane"})), true);
    h.pump();
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main"})), "person");
    h.pump();
    h
}
const A: &str = "membrane::Chat:main:message:100-r1";
const B: &str = "membrane::Chat:main:message:200-r2";
const P: &str = "membrane::Chat:main:message:150-00000001";
fn make(h: &Host, id: &str, text: &str, at: f64, by: &str) { h.born(id, "ChatMessage", props(json!({"text": text, "at": at, "sent_by": by, "via": by})), "person"); h.pump(); }
fn members(h: &Host, ids: &[&str]) { h.write("membrane::Chat:main", "members", json!(ids), "person"); h.pump(); }
fn turn_on(h: &Host, voice: &str) { h.write("Setting:voice.speak", "set", json!(voice), "person"); h.pump(); }

#[test]
fn with_the_switch_empty_a_reply_makes_no_say() {
    let h = host();
    make(&h, A, "hello there", 10.0, "reactor");
    members(&h, &[A]);
    assert!(!h.exists("membrane::Say:100-r1"), "the row is empty by default: Memo speaks nothing");
    assert_eq!(h.get("Setting:voice.speak", "current"), json!(""));
}

#[test]
fn a_reply_makes_one_say_with_its_words_and_the_voice_of_the_row() {
    let h = host();
    turn_on(&h, "memo");
    assert!(matches!(h.get("Setting:voice.speak", "refused"), J::Null) || h.get("Setting:voice.speak", "refused") == json!(""), "the row takes a voice name: {}", h.get("Setting:voice.speak", "refused"));
    assert_eq!(h.get("Setting:voice.speak", "current"), json!("memo"));
    make(&h, A, "hello there", 10.0, "reactor");
    members(&h, &[A]);
    assert_eq!(h.get("membrane::Say:100-r1", "text"), json!("hello there"));
    assert_eq!(h.get("membrane::Say:100-r1", "voice"), json!("memo"));
    members(&h, &[A, A]);
    assert_eq!(h.get("membrane::Say:100-r1", "text"), json!("hello there"), "a message attached twice is spoken once");
    assert_eq!(h.get("membrane::Chat:main", "refused"), J::Null);
}

#[test]
fn a_persons_message_makes_no_say_and_the_next_reply_makes_its_own() {
    let h = host();
    turn_on(&h, "bit");
    make(&h, P, "boop?", 15.0, "");
    members(&h, &[P]);
    assert!(!h.exists("membrane::Say:150-00000001"), "a person's words are not spoken back");
    make(&h, B, "boop!", 20.0, "reactor");
    members(&h, &[P, B]);
    assert_eq!(h.get("membrane::Say:200-r2", "text"), json!("boop!"));
    assert_eq!(h.get("membrane::Say:200-r2", "voice"), json!("bit"));
}

#[test]
fn turning_the_row_off_again_stops_new_says() {
    let h = host();
    turn_on(&h, "memo");
    turn_on(&h, "");
    make(&h, A, "quiet now", 10.0, "reactor");
    members(&h, &[A]);
    assert!(!h.exists("membrane::Say:100-r1"));
}

#[test]
fn a_reply_the_seat_posts_from_the_chat_stages_report_is_spoken_once() {
    let h = host();
    turn_on(&h, "memo");
    make(&h, P, "boop?", 15.0, "");
    members(&h, &[P]);
    h.write("membrane::Chat:main", "report", json!({"id": "300-r3", "text": "boop back", "since": 16.0, "back": true}), "person");
    h.pump();
    assert!(h.exists("membrane::Chat:main:message:300-r3"), "the report is posted as the reactor's message");
    assert_eq!(h.get("membrane::Say:300-r3", "text"), json!("boop back"));
    assert_eq!(h.get("membrane::Say:300-r3", "voice"), json!("memo"));
}

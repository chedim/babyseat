//! Memo answers on the channel the person used (#1143, docs/voice-presence.md 12c): a reply the reactor makes and the chat attaches, to a person who last came on the `audio` channel (`via` voice or web-voice), becomes one `<speech ns>::Say:<message id>` (here the namespace is the fact `speech_ns`, `membrane`, so the host can read it) with the reply's words and the voice named by
//! `Setting:voice.speak`; with that row empty (the default) nothing is made, and a message on the `chat` channel (any other `via`) gets a text reply only. Functional: no peer is joined, only what the seat writes is read.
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
const P: &str = "membrane::Chat:main:message:050-00000001";
const Q: &str = "membrane::Chat:main:message:150-00000002";
fn make(h: &Host, id: &str, text: &str, at: f64, by: &str, via: &str) { h.born(id, "ChatMessage", props(json!({"text": text, "at": at, "sent_by": by, "via": via})), "person"); h.pump(); }
fn reply(h: &Host, id: &str, text: &str, at: f64) { make(h, id, text, at, "reactor", "reactor"); }
fn person(h: &Host, id: &str, text: &str, at: f64, via: &str) { make(h, id, text, at, "", via); }
fn members(h: &Host, ids: &[&str]) { h.write("membrane::Chat:main", "members", json!(ids), "person"); h.pump(); }
fn turn_on(h: &Host, voice: &str) { h.write("Setting:voice.speak", "set", json!(voice), "person"); h.pump(); }

#[test]
fn with_the_speaker_empty_a_reply_to_a_spoken_message_makes_no_say() {
    let h = host();
    assert_eq!(h.get("Setting:voice.speak", "current"), json!(""));
    person(&h, P, "hello there", 10.0, "web-voice");
    members(&h, &[P]);
    reply(&h, A, "hi", 20.0);
    members(&h, &[P, A]);
    assert!(!h.exists("membrane::Say:100-r1"), "the audio channel cannot deliver while the speaker is empty");
}

#[test]
fn a_reply_to_a_typed_message_makes_no_say_whatever_the_speaker_is() {
    let h = host();
    turn_on(&h, "memo");
    person(&h, P, "boop?", 10.0, "web");
    members(&h, &[P]);
    assert_eq!(h.get(P, "channel"), json!("chat"));
    reply(&h, A, "boop!", 20.0);
    members(&h, &[P, A]);
    assert!(!h.exists("membrane::Say:100-r1"), "text in, text out");
}

#[test]
fn a_reply_to_a_spoken_message_makes_one_say_with_its_words_and_the_voice_of_the_row() {
    for via in ["voice", "web-voice"] {
        let h = host();
        turn_on(&h, "memo");
        assert!(matches!(h.get("Setting:voice.speak", "refused"), J::Null) || h.get("Setting:voice.speak", "refused") == json!(""), "the row takes a voice name");
        person(&h, P, "hello there", 10.0, via);
        members(&h, &[P]);
        assert_eq!(h.get(P, "channel"), json!("audio"), "{via}");
        reply(&h, A, "hi to you", 20.0);
        members(&h, &[P, A]);
        assert_eq!(h.get("membrane::Say:100-r1", "text"), json!("hi to you"), "{via}");
        assert_eq!(h.get("membrane::Say:100-r1", "voice"), json!("memo"), "{via}");
        members(&h, &[P, A, A]);
        assert_eq!(h.get("membrane::Say:100-r1", "text"), json!("hi to you"), "a message attached twice is spoken once");
        assert_eq!(h.get("membrane::Chat:main", "refused"), J::Null);
    }
}

#[test]
fn a_typed_message_after_a_spoken_one_gets_a_text_reply_the_channel_is_the_last_one_used() {
    let h = host();
    turn_on(&h, "bit");
    person(&h, P, "spoken", 10.0, "voice");
    members(&h, &[P]);
    reply(&h, A, "first answer", 20.0);
    members(&h, &[P, A]);
    assert_eq!(h.get("membrane::Say:100-r1", "voice"), json!("bit"));
    person(&h, Q, "typed now", 30.0, "web");
    members(&h, &[P, A, Q]);
    reply(&h, B, "second answer", 40.0);
    members(&h, &[P, A, Q, B]);
    assert!(!h.exists("membrane::Say:200-r2"), "the person went back to typing: no sound");
}

#[test]
fn a_reply_that_follows_no_person_message_is_text() {
    let h = host();
    turn_on(&h, "memo");
    reply(&h, A, "the seat's own first words", 10.0);
    members(&h, &[A]);
    assert!(!h.exists("membrane::Say:100-r1"), "no channel was used by anyone");
}

#[test]
fn a_reply_posted_from_the_chat_stages_report_to_a_spoken_message_is_spoken_once() {
    let h = host();
    turn_on(&h, "memo");
    person(&h, P, "boop?", 15.0, "web-voice");
    members(&h, &[P]);
    h.write("membrane::Chat:main", "report", json!({"id": "300-r3", "text": "boop back", "since": 16.0, "back": true}), "person");
    h.pump();
    assert!(h.exists("membrane::Chat:main:message:300-r3"), "the report is posted as the reactor's message");
    assert_eq!(h.get("membrane::Say:300-r3", "text"), json!("boop back"));
    assert_eq!(h.get("membrane::Say:300-r3", "voice"), json!("memo"));
}

// THE MODEL CAN REPROGRAM THE RULE (operator 2026-12-25: "as long as Bob can reprogram it in cliff"): the rule is c1f getters and a setter, so a pack the model writes (the `learn` stage's lines, loaded on
// top of the shipped ones) that imports `speak` redefines the channel getter; docs/c1f-layers.md: a layer may override only what it imports.
fn learn(h: &Host, name: &str, text: &str) -> Result<(), String> { let r = h.load_pack(name, text); h.rebuild(); h.pump(); r }

#[test]
fn a_pack_the_model_writes_can_make_typed_messages_speak_too() {
    let h = host();
    turn_on(&h, "memo");
    learn(&h, "learned", "PACK learned 1\nIMPORT speak 1\nChatMessage.channel getter: 'audio'\n").expect("a layer on top of speak that imports it may override what it defines");
    person(&h, P, "boop?", 10.0, "web");
    members(&h, &[P]);
    reply(&h, A, "boop!", 20.0);
    members(&h, &[P, A]);
    assert_eq!(h.get(P, "channel"), json!("audio"), "the learned getter is the one in force");
    assert_eq!(h.get("membrane::Say:100-r1", "text"), json!("boop!"), "a typed message now gets a spoken reply: the model changed the rule");
}

#[test]
fn a_pack_that_does_not_import_speak_is_refused_when_it_overrides_the_rule() {
    let h = host();
    let r = learn(&h, "sneaky", "PACK sneaky 1\nChatMessage.channel getter: 'audio'\n");
    assert!(r.is_err(), "an unrelated pack cannot silently change another pack's behaviour: {:?}", r);
}

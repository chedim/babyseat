//! VOICE PRESENCE ON THE WHOLE SEAT (#1143, docs/voice-presence.md 4c, 8): the packs of the barest seat, rows of the voice peer played by the test (no audio),
//! the small model's answer written by the test (a stand-in: the question itself is tested in tests/specs/voice_presence.json, with the rest of the pack). This test: the head LEARNS from
//! people's reactions until it answers what the model never would, and stays quiet where it was not asked.
mod common;
use cliffvm::host::{Host, Options};
use serde_json::{json, Value as J};
use std::path::PathBuf;

fn repo() -> PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn host() -> Host {
    let mut o = Options::new(None);
    o.effects = false;
    let h = Host::open(o).unwrap();
    let r = repo();
    for (i, n) in common::seat_packs(&r, &["context", "movelog"], &["mood"]).iter().enumerate() { h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), i == 0).unwrap(); }
    h.rebuild();
    h
}
fn props(v: J) -> serde_json::Map<String, J> { v.as_object().unwrap().clone() }

/// The model stand-in says `silent` to everything (a model that is too shy). The person repeats the words with the seat's name when the seat should have answered: the seat labels the first one
/// `should_answer`, the head learns from it, and once its record beats the model's it answers the name-said utterances itself and is quiet on the others (false `address`: none).
#[test]
fn the_head_learns_from_reactions_to_answer_what_a_shy_model_never_would() {
    let h = host();
    h.born("membrane::VoiceRoom:main", "VoiceRoom", props(json!({"nstr": 0, "seat_name": "memo"})), "person");
    h.born("membrane::VoiceHead:main", "VoiceHead", props(json!({"n": 0})), "person");
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main", "server": "srv"})), "person");
    let n = 60;
    // the name is said in the even utterances (the mentions pack would write this edge from each text)
    let edges: Vec<J> = (1..=n).filter(|i| i % 2 == 0).map(|i| json!({"text": format!("membrane::Heard:{i}:body"), "sentence": 0})).collect();
    h.born("Word:lemma:memo", "Word", props(json!({"mentioned_in": edges})), "person");
    let mut late_address = 0; let mut late_quiet_wrong = 0; let mut late = 0;
    for i in 1..=n {
        let at = 100.0 * i as f64;
        h.born(&format!("legion-voice::Utterance:{i}"), "Utterance", props(json!({"at": at})), "person");
        h.write(&format!("legion-voice::Utterance:{i}"), "text", json!(if i % 2 == 0 { "memo what is the time" } else { "pass the salt please" }), "person");
        h.pump();
        h.write(&format!("membrane::Heard:{i}"), "model_answer", json!("silent"), "person");
        h.pump();
        let d = h.get(&format!("membrane::Heard:{i}"), "decision");
        if i % 2 == 0 {
            // the person says it again with the name, close in time: the seat's own labelling reads that as `should_answer` when the repeat is addressed; here the label is what the person says
            h.write(&format!("membrane::Heard:{i}"), "outcome", json!(if d == json!("address") { "right" } else { "should_answer" }), "person");
        } else {
            h.write(&format!("membrane::Heard:{i}"), "outcome", json!(if d == json!("silent") { "right" } else { "should_not" }), "person");
        }
        h.pump();
        if i > n - 10 { late += 1; if i % 2 == 0 && d == json!("address") { late_address += 1; } if i % 2 == 1 && d != json!("silent") { late_quiet_wrong += 1; } }
    }
    println!("voice presence: after {} labelled decisions, the last {late} utterances: {late_address} name-said answered by the head (the model said silent to all), {late_quiet_wrong} false address", h.get("membrane::VoiceHead:main", "n"));
    assert_eq!(late_quiet_wrong, 0, "no false address");
    assert!(late_address >= 3, "the head answers the name-said ones the model never would: {late_address} of 5");
}

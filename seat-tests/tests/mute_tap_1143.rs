//! THE MICROPHONE BUTTON OF THE FACE (#1143, docs/console-face.md 5f "The microphone button", docs/voice-presence.md 4c): the player reports a tap on its mic button as `kind: "mute"` in
//! `face/touch.json`; the seat's `Face:main` flips the voice peer's `Mic:main.muted` on a FRESH tap and on nothing else, and writes what the button shows (`mic_file`, muted when unknown).
//! Functional: the peer's rows and the host's touch file are made by the test (the fact names the seat's own namespace, so the host can read what the seat writes).
mod common;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};
use std::path::PathBuf;

fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn repo() -> PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn now() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64() }
const MIC: &str = "membrane::Mic:main";
const TOUCH: &str = "membrane::File:face/touch.json";

fn host(facts: J) -> Host {
    let mut o = Options::new(None);
    o.effects = false;
    let h = Host::open(o).unwrap();
    let r = repo();
    for (i, n) in common::seat_packs(&r, &[], &[]).iter().enumerate() { h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), i == 0).unwrap(); }
    h.rebuild();
    cliffvm::host::boot_started(&h, &props(facts), true);
    h.pump();
    h.born("membrane::Face:main", "Face", props(json!({"of": "main"})), "person");
    h.born(TOUCH, "File", props(json!({"path": "face/touch.json", "content": ""})), "person");
    h.pump();
    h
}
fn peer(h: &Host, muted: bool) { h.born(MIC, "Mic", props(json!({"muted": muted})), "person"); h.pump(); }
fn tap(h: &Host, kind: &str, at: f64) { h.write(TOUCH, "content", json!(format!("{{\"at\": {at}, \"kind\": \"{kind}\", \"x\": 3, \"y\": 40}}")), "person"); h.pump(); }
fn both() -> J { json!({"face_ns": "membrane", "voice_ns": "membrane"}) }

#[test]
fn a_fresh_tap_on_the_button_unmutes_and_the_next_one_mutes_again() {
    let h = host(both());
    peer(&h, true);
    tap(&h, "mute", now());
    assert_eq!(h.get(MIC, "muted"), json!(false), "the person's tap is the one write that unmutes");
    tap(&h, "mute", now() + 1.0);
    assert_eq!(h.get(MIC, "muted"), json!(true), "a second tap mutes it again");
}

#[test]
fn a_tap_left_from_before_a_restart_never_flips_the_microphone() {
    let h = host(both());
    peer(&h, true);
    tap(&h, "mute", now() - 600.0);
    assert_eq!(h.get(MIC, "muted"), json!(true), "an old tap is ignored: the microphone stays muted");
}

#[test]
fn a_tap_that_is_not_on_the_button_does_nothing() {
    let h = host(both());
    peer(&h, true);
    for (i, k) in ["tap", "poke", "boop", "down", "up", "move"].iter().enumerate() { tap(&h, k, now() + i as f64); }
    assert_eq!(h.get(MIC, "muted"), json!(true));
}

#[test]
fn with_no_voice_peer_a_tap_makes_nothing() {
    let h = host(json!({"face_ns": "membrane"}));
    tap(&h, "mute", now());
    assert!(!h.exists(MIC), "no voice_ns: the seat makes no microphone row");
}

#[test]
fn the_file_the_button_shows_is_muted_unless_the_peer_says_it_listens() {
    let h = host(both());
    let f = |h: &Host| h.get("membrane::Face:main", "mic_file").as_str().unwrap().to_string();
    assert!(f(&h).contains("true"), "no microphone row yet: muted ({})", f(&h));
    peer(&h, true);
    assert!(f(&h).contains("true"), "muted: {}", f(&h));
    h.write(MIC, "muted", json!(false), "person"); h.pump();
    assert!(f(&h).contains("false"), "listening: {}", f(&h));
    let h2 = host(json!({"face_ns": "membrane"}));
    assert!(f(&h2).contains("true"), "no voice_ns: muted");
}

#[test]
fn a_fresh_seat_is_born_as_bit() {
    // docs/console-face.md 5g, docs/face-forms.md: no `face.character` setting means Bit, the root of the tree
    let h = host(both());
    assert_eq!(h.get("membrane::Face:main", "character"), json!("bit"));
}

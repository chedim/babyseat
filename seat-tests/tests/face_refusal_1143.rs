//! A refusal the face has met no longer holds once the retry landed (operator, 12-28): the face attaches `face/touch.json` at every beat while the console's fs peer is up, and a write the peer was not
//! ready for at the instant its link came up is refused (`Face:main.refused`, an open case of the default watcher). When the file is there and the link is up, the refusal is gone: no case, no asks.
mod common;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
const T0: f64 = 1_800_000_000.0;
fn host(clock: Arc<AtomicU64>) -> Host {
    let store = std::env::temp_dir().join(format!("face-refusal-{}-{}.sqlite3", std::process::id(), common::unique()));
    let mut o = Options::new(Some(store.to_string_lossy().to_string()));
    o.effects = true;
    o.clock = Box::new(move || f64::from_bits(clock.load(Ordering::SeqCst)));
    let h = Host::open(o).unwrap();
    let r = repo();
    for (i, n) in common::seat_packs(&r, &[], &[]).iter().enumerate() { h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), i == 0).unwrap(); }
    h.rebuild();
    cliffvm::host::boot_started(&h, &props(json!({"face_ns": "membrane"})), true);
    h.pump();
    h.born("membrane::Face:main", "Face", props(json!({"of": "main"})), "person");
    h.born("membrane::File:face/touch.json", "File", props(json!({"path": "face/touch.json", "content": ""})), "person");
    h.born("Vm:membrane", "Vm", props(json!({"link": "up"})), "person");
    h.pump();
    h
}

#[test]
fn a_refusal_of_the_touch_file_is_cleared_at_the_next_beat_once_the_file_is_there_and_the_link_is_up() {
    let c = Arc::new(AtomicU64::new(T0.to_bits()));
    let h = host(c.clone());
    h.write("membrane::Face:main", "refused", json!("refused: legion-fs is not connected"), "person");
    h.pump();
    assert!(h.get("membrane::Face:main", "refused").is_string(), "the test planted the stale refusal");
    c.store((T0 + 6.0).to_bits(), Ordering::SeqCst);
    h.tick(); for _ in 0..4 { h.pump(); }
    assert_eq!(h.get("membrane::Face:main", "refused"), J::Null, "the retry landed: nothing is refused now");
}

#[test]
fn a_refusal_stays_while_the_link_is_down() {
    let c = Arc::new(AtomicU64::new(T0.to_bits()));
    let h = host(c.clone());
    h.write("Vm:membrane", "link", json!("gone"), "person");
    h.write("membrane::Face:main", "refused", json!("refused: legion-fs is not connected"), "person");
    h.pump();
    c.store((T0 + 6.0).to_bits(), Ordering::SeqCst);
    h.tick(); for _ in 0..4 { h.pump(); }
    assert!(h.get("membrane::Face:main", "refused").is_string(), "a peer that is not there leaves the refusal");
}

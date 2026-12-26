//! A Memory note must not search for what it reminds of until something reads it (#1143, Memo's seat 2026-12-26: `SemText.assoc_source` took all the CPU).
//! `Memory.asked` is true for every note, and `assoc_source` / `assoc_line` / `reminds` / `associations` were EAGER getters, so each note ran the native `recall` over every
//! vector, and every vector that landed (the embedding queue lands them all day) re-ran it for ALL the notes. Read where it is asked, the recall runs for the reader only.
//! The engine's own eval accounting (`Stats:eval`) counts the evaluations: with notes x landings they would be thousands, with the reader alone they are the landings.
mod common;

use cliffvm::host::{self, Host, Options};
use serde_json::{json, Map, Value as J};
use std::path::PathBuf;

fn repo() -> PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
const MAKER: &str = "PACK stormmaker 1\nProbe.r getter: ${this.of}['reminds']\nIMPORT semtext 1\nIMPORT chat 1\nBox.go on-setter make:\n  ALWAYS:\n    membrane::Chat:main:message[this.k] = ChatMessage(text: this.t, at: this.at)\n    membrane::Chat:main:message[this.k]:body = SemText(text: this.t)\n    membrane::Chat:main:message[this.k]:body.mention = True\n";

fn seat() -> (Host, std::sync::Arc<std::sync::atomic::AtomicU64>) {
    cliffvm::expr::set_eval_time_ms(Some(10_000));
    let now = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(1000));
    let n2 = now.clone();
    let mut o = Options::new(None);
    o.effects = false;
    o.clock = Box::new(move || n2.load(std::sync::atomic::Ordering::SeqCst) as f64);
    let h = Host::open(o).unwrap();
    let r = repo();
    for (i, n) in common::seat_packs(&r, &["movelog"], &[]).iter().enumerate() {
        h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), i == 0).unwrap_or_else(|e| panic!("{n}: {e}"));
    }
    let l = h.load_app(&r.join("membrane/apps/barest.c1f"), false).unwrap();
    assert!(l.msgs.is_empty(), "the app loads clean: {:?}", l.msgs);
    h.load_pack("stormmaker", MAKER).unwrap();
    h.rebuild();
    host::boot_started(&h, &props(json!({"chat_claude_bin": "/usr/bin/true", "seat_default": "claude", "chat_auth": "login"})), true);
    h.pump();
    (h, now)
}
fn calls(h: &Host, prop: &str) -> u64 {
    h.get("Stats:eval", "top_total").as_array().unwrap().iter().filter(|r| r["prop"] == json!(prop)).map(|r| r["calls"].as_u64().unwrap()).sum()
}

#[test]
fn a_memory_note_does_not_search_for_what_it_reminds_of_when_vectors_land() {
    let (h, now) = seat();
    h.enable_stats(10.0);
    let (notes, landings) = (120usize, 40usize);
    for i in 0..notes {
        let e = format!("Memory:n{i}");
        h.born(&e, "Memory", props(json!({})), "person"); h.pump();
        h.write(&e, "text", json!(format!("Quokka number {i} eats grass at dawn.")), "person"); h.pump();
        let ve = format!("Vector:of:{e}:s:0");
        h.born(&ve, "Vector", props(json!({"of": e, "start": 0})), "person");
        h.write(&ve, "v", json!([1.0, (i as f64) / 100.0, 0.5]), "person"); h.pump();
    }
    // the person's message the chat waits on: the one text that IS asked
    h.born("Box:q", "Box", props(json!({"k": "q", "t": "Where do quokkas eat?", "at": 5.0})), "person"); h.pump();
    h.write("Box:q", "go", json!(true), "person"); h.pump();
    h.write("membrane::Chat:main:message:q", "queued", json!(true), "person"); h.pump();
    h.write("Stats:eval", "reset", json!(true), "person");
    now.store(1001, std::sync::atomic::Ordering::SeqCst);
    h.tick();
    let before = calls(&h, "assoc_source");
    assert_eq!(before, 0, "the table is cleared");
    for i in 0..landings {
        let e = format!("Memory:n{i}");
        let ve = format!("Vector:of:{e}:s:1");
        h.born(&ve, "Vector", props(json!({"of": e, "start": 1})), "person");
        h.write(&ve, "v", json!([0.3, 0.2 + (i as f64) / 100.0, 0.9]), "person"); h.pump();
        // each text that lands for the first time counts in the move log (packs/movelog.c1f), which every recall reads
        h.write("MoveLog:all", "n", json!(1000 + i), "person"); h.pump();
    }
    now.store(1100, std::sync::atomic::Ordering::SeqCst);
    h.tick();
    let ran = calls(&h, "assoc_source") - before;
    assert!(ran <= landings as u64, "{ran} assoc_source evaluations for {landings} landings over {notes} notes: only the asked text may search");
    // read where it is asked, a note still says what it reminds of
    // read where it is asked (by an eager getter, as the door's reply and the chat's waiting list are), a note still says what it reminds of, its age too
    h.born("Probe:a", "Probe", props(json!({"of": "Memory:n3"})), "person"); h.pump();
    let r = h.get("Probe:a", "r");
    let r = r.as_str().unwrap_or("");
    assert!(r.contains("Quokka number") && (r.contains(" ago") || r.contains("just now")), "{r}");
}

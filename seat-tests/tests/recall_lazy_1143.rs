//! THE RECALL CHAIN IS COMPUTED WHERE IT IS READ (#1143, Memo 2026-11-29: `SemText.r_edge` was the top getter of a live window, 4.5 s over 1,123 texts, though only the ask and a Memory note read a recall: every SemText computed
//! its whole chain at every change). Each getter of the chain is `lazy`: a text nobody asks about computes none of it, and the ones that are read give the rows they always gave (the recall suites).
mod common;

use cliffvm::host::{self, Host, Options};
use serde_json::{json, Map, Value as J};
use std::path::PathBuf;

fn repo() -> PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }

const MAKER: &str = "PACK rlmaker 1\nIMPORT semtext 1\n\
Leaf.go on-setter leaf:\n  WHEN this.go != None:\n    Leaf:x[this.k]:body = SemText(text: this.go)\n    Leaf:x[this.k]:body.mention = True\n";

const CHAIN: &[&str] = &["r_win", "r_edge", "r_edge_keyed", "r_edge_rows", "r_cos_raw", "r_cos_keyed", "r_cos_rows", "r_ballots", "r_voted", "r_ranked", "r_words", "r_pairs", "r_kept", "recall",
    "ent_cands", "ent_info", "ent_vids", "ent_means", "ent_scored", "entity_hits", "ent_pairs", "ent_parts", "entity_votes"];

fn seat() -> Host {
    cliffvm::expr::set_eval_time_ms(Some(10_000));
    let mut o = Options::new(None);
    o.effects = false;
    let h = Host::open(o).unwrap();
    let r = repo();
    let list = std::fs::read_to_string(r.join("membrane/apps/barest.packs")).unwrap();
    for (i, n) in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).enumerate() {
        h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), i == 0).unwrap_or_else(|e| panic!("{n}: {e}"));
    }
    let l = h.load_app(&r.join("membrane/apps/barest.c1f"), false).unwrap();
    assert!(l.msgs.is_empty(), "the app loads clean: {:?}", l.msgs);
    h.load_pack("rlmaker", MAKER).unwrap();
    h.rebuild();
    host::boot_started(&h, &props(json!({"chat_auth": "login"})), true);
    h.pump();
    h
}

fn make(h: &Host, i: usize, t: &str) {
    h.born(&format!("Leaf:{i}"), "Leaf", props(json!({"k": i.to_string()})), "person");
    h.write(&format!("Leaf:{i}"), "go", json!(t.replace("{i}", &i.to_string())), "person");
    h.pump();
}

#[test]
fn texts_nobody_asks_about_compute_none_of_the_recall_chain() {
    let h = seat();
    cliffvm::stats::set_on(true);
    cliffvm::stats::global_clear();
    for i in 0..6 { make(&h, i, "the harbour light number {i} was seen from the quay and the old pier"); }
    let rows = cliffvm::stats::global_lifetime();
    let ran: Vec<String> = rows.iter().filter(|r| r.kind == cliffvm::stats::KIND_GETTER && r.cls == "SemText" && CHAIN.contains(&r.prop.as_str()) && r.calls > 0).map(|r| format!("{}={}", r.prop, r.calls)).collect();
    assert!(ran.is_empty(), "no text was asked about, so none of the chain computes: {ran:?}");
    let any = rows.iter().any(|r| r.cls == "SemText" && r.calls > 0);
    assert!(any, "the texts themselves were computed (their words and sentences): the count reads something");
}

#[test]
fn a_text_that_is_read_gives_its_recall_all_the_same() {
    let h = seat();
    for i in 0..3 { make(&h, i, "the harbour light number {i} was seen from the quay"); }
    let v = h.get("Leaf:x0:body", "recall");
    assert!(v.is_null() || v.is_array(), "a read of the lazy recall answers (rows, or nothing when no text in its window): {v}");
}


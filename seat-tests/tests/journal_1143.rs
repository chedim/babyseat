//! `Journal` (#1143, operator 2026-12-15: "memo cant reach the db"): the seat's OWN journal as an entity. The seat's own store is never a `SqlSource`, but a getter's `sql()` reads it;
//!   Journal:<name> {like_eid, like_writer, n}   `rows` = the newest journal rows (k, op, writer, eid, prop, ts), newest first, `n` of them (default 50, no ceiling).
mod common;

use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn pack(n: &str) -> String { std::fs::read_to_string(repo().join(format!("membrane/packs/{n}.c1f"))).unwrap_or_else(|e| panic!("{n}.c1f: {e}")) }
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn host() -> Host {
    let d = std::env::temp_dir().join(format!("journal-{}-{}", std::process::id(), common::unique()));
    std::fs::create_dir_all(&d).unwrap();
    let n = Arc::new(AtomicU64::new(0));
    let h = Host::open({ let mut o = Options::new(Some(d.join("field.sqlite3").to_string_lossy().to_string())); o.clock = Box::new(move || 1000.0 + n.fetch_add(1, Ordering::SeqCst) as f64); o }).unwrap();
    for p in ["entity", "boot", "journal"] { h.load_pack(p, &pack(p)).unwrap_or_else(|e| panic!("pack {p}: {e}")); }
    h.rebuild();
    h
}
fn put(h: &Host, eid: &str, cls: &str, p: J) { if h.get(eid, "cls").is_null() { h.born(eid, cls, props(p), "person"); } else { for (k, v) in p.as_object().unwrap() { h.write(eid, k, v.clone(), "person"); } } h.pump(); }
fn rows(h: &Host, j: &str) -> Vec<J> {
    for _ in 0..200 { h.pump(); let r = h.get(j, "rows"); if let Some(a) = r.as_array() { return a.clone(); } std::thread::sleep(std::time::Duration::from_millis(20)); }
    panic!("no rows: {:?}", h.get(j, "rows"))
}

#[test]
fn the_seats_own_journal_is_read_as_rows_newest_first() {
    let h = host();
    for i in 0..5 { put(&h, &format!("Note:n{i}"), "Note", json!({"text": format!("t{i}")})); }
    put(&h, "Journal:all", "Journal", json!({"n": 3}));
    let r = rows(&h, "Journal:all");
    assert_eq!(r.len(), 3, "at most n: {r:?}");
    let ks: Vec<String> = r.iter().map(|x| x["k"].as_str().unwrap().to_string()).collect();
    assert!(ks.windows(2).all(|w| w[0] > w[1]), "newest first: {ks:?}");
    for k in ["k", "op", "writer", "eid", "prop", "ts"] { assert!(r[0].get(k).is_some(), "a row has {k}: {}", r[0]); }
}

#[test]
fn the_filters_are_bound_like_patterns_and_a_quote_is_only_a_value() {
    let h = host();
    put(&h, "Note:alpha", "Note", json!({"text": "a"}));
    put(&h, "Other:beta", "Other", json!({"text": "b"}));
    put(&h, "Journal:notes", "Journal", json!({"like_eid": "Note:%", "n": 50}));
    let r = rows(&h, "Journal:notes");
    assert!(!r.is_empty() && r.iter().all(|x| x["eid"].as_str().unwrap().starts_with("Note:")), "{r:?}");
    put(&h, "Journal:evil", "Journal", json!({"like_eid": "x' OR '1'='1"}));
    assert!(rows(&h, "Journal:evil").is_empty(), "an injection string is a pattern that matches nothing");
}

#[test]
fn the_number_of_rows_has_a_default_and_no_ceiling() {
    let h = host();
    for i in 0..60 { put(&h, &format!("Note:m{i}"), "Note", json!({"text": "x"})); }
    put(&h, "Journal:d", "Journal", json!({}));
    assert_eq!(rows(&h, "Journal:d").len(), 50, "the default is 50");
    put(&h, "Journal:big", "Journal", json!({"n": 100000}));
    assert!(rows(&h, "Journal:big").len() > 50, "more than the default when asked, no ceiling");
}

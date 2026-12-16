//! The `memory` pack (#1143, operator 2026-12-15): Memo's own durable notes, in the SQLite file of `SqlSource:memory` (declared by the launcher). The seat in DERIVATION mode keeps no entity
//! across a restart (only packs persist), so the QUERIES that read and write the notes are seeded by this pack every time the source gets its path, never written by hand.
//!   SqlQuery:mem_add {INSERT}   SqlQuery:mem_notes {the newest 50, born as `SqlRow:row:mem_notes:<id>`}   SqlQuery:mem_init (the table, made at every start)
mod common;

use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn pack(n: &str) -> String { std::fs::read_to_string(repo().join(format!("membrane/packs/{n}.c1f"))).unwrap_or_else(|e| panic!("{n}.c1f: {e}")) }
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }

fn tmp(tag: &str) -> std::path::PathBuf {
    let n = common::unique();
    let d = std::env::temp_dir().join(format!("sqldrv-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(d.join(".membrane")).unwrap();
    d.canonicalize().unwrap()
}
fn store_path(d: &std::path::Path) -> String { d.join(".membrane/field.sqlite3").to_string_lossy().to_string() }
fn ticking() -> Box<dyn Fn() -> f64 + Send + Sync> {
    let n = Arc::new(AtomicU64::new(0));
    Box::new(move || 1000.0 + n.fetch_add(1, Ordering::SeqCst) as f64)
}
fn host_at(d: &std::path::Path) -> Host {
    let h = Host::open({ let mut o = Options::new(Some(store_path(d))); o.clock = ticking(); o }).unwrap();
    for n in ["entity", "boot", "sql", "sqlrow", "memory"] { h.load_pack(n, &pack(n)).unwrap_or_else(|e| panic!("pack {n}: {e}")); }
    h.load_stored_entities();                      // what the launcher does after the packs: the entities of an earlier run come back
    h.rebuild();
    h
}
fn pump_until(h: &Host, mut done: impl FnMut(&Host) -> bool) {
    let wt = h.waiter();
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(20) {
        h.pump();
        if done(h) { return; }
        if let Some(w) = &wt { w.wait(Some(Duration::from_millis(30))); }
    }
    panic!("timed out: {:?}", h.snapshot());
}

/// a small SQLite file: table t(id, name, n) with three rows
fn make_db(path: &std::path::Path) {
    let cx = rusqlite::Connection::open(path).unwrap();
    cx.execute_batch("CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT, n REAL); INSERT INTO t VALUES (1,'ada',1.5),(2,'bob',2.5),(3,'cy',NULL);").unwrap();
}
/// (the host-level stand-in for the model's `entity_write`: the door's tools pack births the entity on its first write, sql_door_1143.rs goes through the door)
fn put(h: &Host, eid: &str, cls: &str, p: J) {
    if h.get(eid, "cls").is_null() { h.born(eid, cls, props(p), "person"); } else { for (k, v) in p.as_object().unwrap() { h.write(eid, k, v.clone(), "person"); } }
    h.pump();
}
fn source(h: &Host, name: &str, path: &std::path::Path, mode: Option<&str>) {
    let mut p = json!({"path": path.to_string_lossy()});
    if let Some(m) = mode { p["mode"] = json!(m); }
    put(h, &format!("SqlSource:{name}"), "SqlSource", p);
}
fn query(h: &Host, name: &str, source: &str, sql: &str) {
    put(h, &format!("SqlQuery:{name}"), "SqlQuery", json!({"source": source, "sql": sql}));
}
/// write `run` and wait for the receipt of THIS id
fn run(h: &Host, q: &str, id: &str, args: J) -> J { run_with(h, q, json!({"id": id, "args": args})) }
fn run_with(h: &Host, q: &str, req: J) -> J {
    let id = req["id"].clone();
    h.write(&format!("SqlQuery:{q}"), "run", req, "person");
    pump_until(h, |h| h.get(&format!("SqlQuery:{q}"), "run_result")["id"] == id);
    h.get(&format!("SqlQuery:{q}"), "run_result")
}


fn started(d: &std::path::Path) -> Host {
    let h = host_at(d);
    let facts = props(json!({"sql_sources": [{"name": "memory", "path": d.join("memory.sqlite").to_string_lossy(), "mode": "rw"}]}));
    cliffvm::host::boot_started(&h, &facts, true);
    h.pump();
    h
}
fn notes_in_file(d: &std::path::Path) -> Vec<(String, String)> {
    let cx = rusqlite::Connection::open(d.join("memory.sqlite")).unwrap();
    let mut st = cx.prepare("SELECT topic, text FROM note ORDER BY id").unwrap();
    st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|x| x.unwrap()).collect()
}

#[test]
fn at_start_the_table_is_made_the_queries_are_seeded_and_an_added_note_is_read_back_as_a_row() {
    let d = tmp("mem");
    rusqlite::Connection::open(d.join("memory.sqlite")).unwrap();            // the launcher makes the (empty) file
    let h = started(&d);
    pump_until(&h, |h| h.get("SqlQuery:mem_init", "run_result")["status"] == json!("ok"));
    assert_eq!(h.get("SqlQuery:mem_notes", "rows_table"), json!("note")); assert_eq!(h.get("SqlQuery:mem_notes", "rows_key"), json!("id"));
    let r = run(&h, "mem_add", "a1", json!(["plan", "first note", 1.0]));
    assert_eq!(r["status"], json!("ok"), "{r}"); assert_eq!(r["changes"], json!(1));
    pump_until(&h, |h| h.get("SqlRow:row:mem_notes:1", "cells") != J::Null);
    assert_eq!(h.get("SqlRow:row:mem_notes:1", "cells")["text"], json!("first note"), "the listing runs again by itself after an add");
    assert_eq!(notes_in_file(&d), vec![("plan".into(), "first note".into())]);
}

#[test]
fn a_restart_seeds_the_queries_again_and_the_notes_come_back_as_rows() {
    let d = tmp("mem2");
    rusqlite::Connection::open(d.join("memory.sqlite")).unwrap();
    { let h = started(&d); pump_until(&h, |h| h.get("SqlQuery:mem_init", "run_result")["status"] == json!("ok")); run(&h, "mem_add", "a1", json!(["t", "kept", 1.0])); pump_until(&h, |h| h.get("SqlRow:row:mem_notes:1", "cells") != J::Null); }
    let h2 = started(&d);
    pump_until(&h2, |h| h2.get("SqlRow:row:mem_notes:1", "cells") != J::Null);
    assert_eq!(h2.get("SqlRow:row:mem_notes:1", "cells")["text"], json!("kept"), "the note is in the file, the row is born again at start");
}

#[test]
fn without_a_memory_source_nothing_is_seeded() {
    let d = tmp("mem3");
    let h = host_at(&d);
    cliffvm::host::boot_started(&h, &props(json!({})), true);
    h.pump();
    assert_eq!(h.get("SqlQuery:mem_add", "sql"), J::Null, "no source, no queries");
}

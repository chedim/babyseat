//! `SqlRow` (#1143, operator 2026-12-15): a row of a second SQLite file as an ENTITY, a pointer, never a copy in the seat's store (the class is VIRTUAL).
//!   A `SqlQuery` with `rows_table` and `rows_key` births `SqlRow:row:<query>:<key value>` (a constructor's target starts with a literal `Class:name`, so the fixed `row`) {cells, query, table, key} for each row its run returns.
//!   `SqlRow.set = {col, value}` is ONE bound UPDATE of that row on the query's source (`rw`); `SqlRow.drop = true` is ONE DELETE and the entity goes.
//!   The column name must be one the row has (and hold no quote): it is spliced into the statement, the value and the key are bound.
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
    for n in ["entity", "boot", "sql", "sqlrow"] { h.load_pack(n, &pack(n)).unwrap_or_else(|e| panic!("pack {n}: {e}")); }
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

fn rw_db(d: &std::path::Path) -> std::path::PathBuf { let p = d.join("mem.db"); make_db(&p); p }
fn db_rows(p: &std::path::Path) -> Vec<(i64, String)> {
    let cx = rusqlite::Connection::open(p).unwrap();
    let mut st = cx.prepare("SELECT id, name FROM t ORDER BY id").unwrap();
    st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|x| x.unwrap()).collect()
}
/// a rw source `mem`, a query `all` that births rows of table t keyed by id, run once
fn born(h: &Host, d: &std::path::Path) {
    source(h, "mem", &rw_db(d), Some("rw"));
    put(h, "SqlQuery:all", "SqlQuery", json!({"source": "mem", "sql": "SELECT id, name, n FROM t ORDER BY id", "rows_table": "t", "rows_key": "id"}));
    let r = run(h, "all", "r1", json!([]));
    assert_eq!(r["status"], json!("ok"), "{r}");
    h.pump();
}
fn settle(h: &Host, mut ok: impl FnMut(&Host) -> bool) { pump_until(h, |h| ok(h)); }

#[test]
fn a_query_that_names_a_table_and_a_key_births_a_row_entity_for_each_row() {
    let d = tmp("born");
    let h = host_at(&d);
    born(&h, &d);
    settle(&h, |h| h.get("SqlRow:row:all:3", "cells") != J::Null);
    assert_eq!(h.get("SqlRow:row:all:1", "cells"), json!({"id": 1, "name": "ada", "n": 1.5}));
    assert_eq!(h.get("SqlRow:row:all:2", "cells"), json!({"id": 2, "name": "bob", "n": 2.5}));
    assert_eq!(h.get("SqlRow:row:all:3", "cells")["name"], json!("cy"));
    assert_eq!(h.get("SqlRow:row:all:2", "kind"), json!("sql_row"));
    assert_eq!(h.get("SqlRow:row:all:2", "table"), json!("t")); assert_eq!(h.get("SqlRow:row:all:2", "key"), json!("id")); assert_eq!(h.get("SqlRow:row:all:2", "query"), json!("all"));
    assert_eq!(h.get("SqlRow:row:all:4", "cells"), J::Null, "no fifth row");
}

#[test]
fn a_query_without_a_table_and_key_births_no_rows() {
    let d = tmp("plain");
    let h = host_at(&d);
    source(&h, "mem", &rw_db(&d), Some("rw"));
    query(&h, "all", "mem", "SELECT id, name FROM t");
    let r = run(&h, "all", "r1", json!([])); assert_eq!(r["status"], json!("ok"));
    h.pump();
    assert_eq!(h.get("SqlRow:row:all:1", "cells"), J::Null, "the receipt's rows stay a list on the receipt");
}

#[test]
fn the_rows_are_pointers_not_stored_they_are_gone_after_a_restart_until_the_query_runs_again() {
    let d = tmp("virtual");
    { let h = host_at(&d); born(&h, &d); settle(&h, |h| h.get("SqlRow:row:all:2", "cells") != J::Null); }
    let h2 = host_at(&d);
    assert_eq!(h2.get("SqlRow:row:all:2", "cells"), J::Null, "a virtual entity is never restored");
    assert_eq!(h2.get("SqlQuery:all", "rows_table"), json!("t"), "the query is stored: it comes back");
    let r = run(&h2, "all", "again", json!([])); assert_eq!(r["status"], json!("ok"));
    settle(&h2, |h| h.get("SqlRow:row:all:2", "cells") != J::Null);
    assert_eq!(h2.get("SqlRow:row:all:2", "cells")["name"], json!("bob"), "and the rows are born again from the file");
}

#[test]
fn set_is_one_bound_update_of_that_row_and_the_cells_follow_the_file() {
    let d = tmp("set");
    let h = host_at(&d);
    born(&h, &d);
    settle(&h, |h| h.get("SqlRow:row:all:2", "cells") != J::Null);
    h.write("SqlRow:row:all:2", "set", json!({"col": "name", "value": "bobby"}), "person");
    settle(&h, |h| h.get("SqlRow:row:all:2", "cells")["name"] == json!("bobby"));
    assert_eq!(db_rows(&d.join("mem.db")), vec![(1, "ada".into()), (2, "bobby".into()), (3, "cy".into())], "the file changed, that row only");
    assert_eq!(h.get("SqlRow:row:all:1", "cells")["name"], json!("ada"));
    h.write("SqlRow:row:all:2", "set", json!({"col": "name", "value": "x' OR '1'='1"}), "person");
    settle(&h, |h| h.get("SqlRow:row:all:2", "cells")["name"] == json!("x' OR '1'='1"));
    assert_eq!(db_rows(&d.join("mem.db"))[0], (1, "ada".into()), "a value is only a value: no other row is touched");
}

#[test]
fn a_column_the_row_does_not_have_or_that_holds_a_quote_is_refused_and_nothing_is_written() {
    let d = tmp("refuse");
    let h = host_at(&d);
    born(&h, &d);
    settle(&h, |h| h.get("SqlRow:row:all:2", "cells") != J::Null);
    for (i, col) in ["nope", "name\" = 'x' --", "id\"; DROP TABLE t; --"].iter().enumerate() {
        h.write("SqlRow:row:all:2", "set", json!({"col": col, "value": "z"}), "person");
        settle(&h, |h| h.get("SqlRow:row:all:2", "set_error") != J::Null && h.get("SqlRow:row:all:2", "set_error_n") == json!(i + 1));
        assert!(h.get("SqlRow:row:all:2", "set_error").as_str().unwrap().contains("column"), "{}", h.get("SqlRow:row:all:2", "set_error"));
    }
    assert_eq!(db_rows(&d.join("mem.db")), vec![(1, "ada".into()), (2, "bob".into()), (3, "cy".into())], "the file is as it was");
}

#[test]
fn drop_deletes_that_row_in_the_file_and_the_entity_goes() {
    let d = tmp("drop");
    let h = host_at(&d);
    born(&h, &d);
    settle(&h, |h| h.get("SqlRow:row:all:2", "cells") != J::Null);
    h.write("SqlRow:row:all:2", "drop", json!(true), "person");
    settle(&h, |h| h.get("SqlRow:row:all:2", "cells") == J::Null);
    assert_eq!(db_rows(&d.join("mem.db")), vec![(1, "ada".into()), (3, "cy".into())]);
    assert_eq!(h.get("SqlRow:row:all:1", "cells")["name"], json!("ada"), "the others stay");
}

#[test]
fn a_read_only_source_refuses_a_row_write_and_says_so() {
    let d = tmp("ro");
    let h = host_at(&d);
    source(&h, "mem", &rw_db(&d), None);
    put(&h, "SqlQuery:all", "SqlQuery", json!({"source": "mem", "sql": "SELECT id, name, n FROM t ORDER BY id", "rows_table": "t", "rows_key": "id"}));
    run(&h, "all", "r1", json!([]));
    settle(&h, |h| h.get("SqlRow:row:all:1", "cells") != J::Null);
    h.write("SqlRow:row:all:1", "set", json!({"col": "name", "value": "z"}), "person");
    settle(&h, |h| h.get("SqlRow:row:all:1", "set_error") != J::Null);
    assert!(h.get("SqlRow:row:all:1", "set_error").as_str().unwrap().contains("rw"), "{}", h.get("SqlRow:row:all:1", "set_error"));
    assert_eq!(db_rows(&d.join("mem.db"))[0], (1, "ada".into()));
}

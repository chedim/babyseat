//! The seat with the REAL graphlink-sql peer (docs/graph-link.md, section 18d): `SqlQuery:<name>.send = {id, args, max_rows}` makes `sql::Query:<name>:<n>` of the peer over its one database file, the peer runs it,
//! and `run_result` and the getters (`rows`, `changes`, `status`) read it. A second database is a second peer (its own namespace). The peer is the program of `CLIFFVM_DIST/bin/graphlink-sql`.
#![cfg(all(feature = "bin", unix))]
mod common;

use serde_json::json;

fn tmp(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("sql-peer-{tag}-{}-{}", std::process::id(), common::unique()));
    std::fs::create_dir_all(&d).unwrap();
    d.canonicalize().unwrap()
}
fn wait_has(seat: &common::PeerSeat, spec: &str, prop: &str, has: &str) -> String {
    common::wait_for(&format!("{spec}.{prop} to hold {has}"), common::WAIT, || { let t = seat.read(spec, prop); if t.contains(has) { Some(t) } else { None } })
}

#[test]
fn a_statement_is_run_by_the_sql_peer_and_its_rows_and_changes_are_read_back() {
    let dir = tmp("seat");
    let db = dir.join("words.sqlite");
    rusqlite::Connection::open(&db).unwrap().execute_batch("CREATE TABLE syn (w TEXT, s TEXT); INSERT INTO syn VALUES ('big','large'),('big','huge'),('small','tiny');").unwrap();
    let (a, b) = (common::peer_name("sa"), common::peer_name("sb"));
    let ro = common::peer_decl("sql", &a, "sql", &["--db", db.to_str().unwrap(), "--mode", "ro"]);
    let rw = common::peer_decl("sql", &b, "sqlrw", &["--db", db.to_str().unwrap(), "--mode", "rw"]);
    let seat = common::start_peer_seat(&dir, vec![ro, rw], &["pending_s=3".to_string()]);
    seat.peers_up("sql"); seat.peers_up("sqlrw");
    seat.write("SqlQuery:syn", "sql", json!("SELECT s FROM syn WHERE w = ? ORDER BY s"));
    seat.write("SqlQuery:syn", "send", json!({"id": "1", "args": ["big"]}));
    wait_has(&seat, "SqlQuery:syn", "rows", "huge");
    assert_eq!(seat.cliff("${'SqlQuery:syn'}['run_result']['rows']").replace(' ', ""), r#"[{"s":"huge"},{"s":"large"}]"#);
    assert!(seat.read("SqlQuery:syn", "status").contains("ok"));
    // the peer's own entity shows the same rows; a value is bound, never spliced
    seat.write("SqlQuery:syn", "send", json!({"id": "2", "args": ["big' OR '1'='1"]}));
    common::wait_for("the second run", common::WAIT, || if seat.cliff("${'SqlQuery:syn'}['run_result']['id']").contains('2') { Some(()) } else { None });
    assert_eq!(seat.cliff("${'SqlQuery:syn'}['run_result']['rows']").replace(' ', ""), "[]");
    // max_rows cuts the rows and says so
    seat.write("SqlQuery:syn", "sql", json!("SELECT s FROM syn ORDER BY s"));
    seat.write("SqlQuery:syn", "send", json!({"id": "3", "args": [], "max_rows": 1}));
    common::wait_for("the cut run", common::WAIT, || if seat.cliff("${'SqlQuery:syn'}['run_result']['truncated']").to_lowercase().contains("true") { Some(()) } else { None });
    // a read-only peer refuses a write with SQLite's words; a read-write one makes it, and `changes` says how many rows moved
    seat.write("SqlQuery:ins", "sql", json!("INSERT INTO syn VALUES (?, ?)"));
    seat.write("SqlQuery:ins", "send", json!({"id": "w1", "args": ["a", "b"]}));
    wait_has(&seat, "SqlQuery:ins", "status", "error");
    seat.write("SqlQuery:ins", "retire", json!(true));
    seat.write("SqlQuery:ins2", "source", json!("sqlrw"));
    seat.write("SqlQuery:ins2", "sql", json!("INSERT INTO syn VALUES (?, ?)"));
    seat.write("SqlQuery:ins2", "send", json!({"id": "w2", "args": ["a", "b"]}));
    wait_has(&seat, "SqlQuery:ins2", "changes", "1");
    let n: i64 = rusqlite::Connection::open(&db).unwrap().query_row("SELECT count(*) FROM syn WHERE w = 'a'", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1, "the write reached the file");
}

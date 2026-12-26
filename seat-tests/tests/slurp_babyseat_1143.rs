//! babyslurp, the old babyseat adapter (docs/babyslurp.md, #1143): a SYNTHETIC old-shape store (invented content, built here) is read through the REAL graphlink-sql peer (`--mode ro`) of a seat that has the app;
//! both old chat shapes become turns in order, the notes come across, the source file is byte for byte what it was, and a second slurp writes nothing.
#![cfg(all(feature = "bin", unix))]
mod common;
use serde_json::{json, Value as J};

fn tmp(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("slurp-bs-{tag}-{}-{}", std::process::id(), common::unique()));
    std::fs::create_dir_all(&d).unwrap();
    d.canonicalize().unwrap()
}
const M: &str = "membrane::Chat:main:message:";
fn old_store(path: &std::path::Path) {
    let c = rusqlite::Connection::open(path).unwrap();
    // an OLD shape: no `cls`, no `updated` (the engine adds them when it opens a store; nothing here opens it)
    c.execute_batch("CREATE TABLE c_field (k TEXT PRIMARY KEY, body TEXT NOT NULL); CREATE TABLE c_journal (k INTEGER PRIMARY KEY, body TEXT)").unwrap();
    let put = |k: &str, cls: &str, props: J| { c.execute("INSERT INTO c_field (k, body) VALUES (?1, ?2)", (k, json!({"cls": cls, "props": props}).to_string())).unwrap(); };
    let cm = json!(["cls:chat", "cls:chatmessage"]);
    // the first shape: a person's message, its `:turn` and `:turn:response`
    put(&format!("{M}100000-1"), "Chat", json!({"text": "old hello", "at": 100.0, "parents": cm}));
    put(&format!("{M}100000-1:turn"), "Chat", json!({"ended": 150.0, "parents": ["cls:chat", "cls:chatturn"]}));
    put(&format!("{M}100000-1:turn:response"), "Chat", json!({"text": "old reply", "parents": ["cls:chat", "cls:chatresponse"]}));
    put(&format!("{M}100000-1:body"), "SemText", json!({"text": "old hello"}));
    put(&format!("{M}200000-2"), "Chat", json!({"text": "and then", "at": 200.0, "parents": cm}));
    // this build's shape: linked messages, a reply is a message of its own
    put(&format!("{M}300000-3"), "Chat", json!({"text": "new person message", "at": 300.0, "sent_by": "alice", "parents": cm}));
    put(&format!("{M}350000-4"), "Chat", json!({"text": "new seat reply", "at": 350.0, "sent_by": "reactor", "parents": cm}));
    // a turn the migration already made a message of: the response is NOT made twice
    put(&format!("{M}400000-5"), "Chat", json!({"text": "migrated question", "at": 400.0, "parents": cm}));
    put(&format!("{M}400000-5:turn"), "Chat", json!({"ended": 450.0, "parents": ["cls:chat", "cls:chatturn"]}));
    put(&format!("{M}400000-5:turn:response"), "Chat", json!({"text": "migrated answer", "parents": ["cls:chat", "cls:chatresponse"]}));
    put(&format!("{M}450000-p"), "Chat", json!({"text": "migrated answer", "at": 450.0, "sent_by": "reactor", "parents": cm}));
    // another chat is not this one's
    put("membrane::Chat:side:message:500000-9", "Chat", json!({"text": "SIDE-CHAT-MARKER", "at": 500.0, "parents": cm}));
    put("membrane::Memory:n1", "Memory", json!({"text": "remember the milk", "at": 10.0}));
    put("membrane::Memory:n2", "Memory", json!({"text": "the second note"}));
    put("membrane::Config:settings", "Config", json!({"text": "SETTINGS-MARKER"}));
    c.execute("INSERT INTO c_journal (k, body) VALUES (1, '{}')", ()).unwrap();
}
fn q(p: &common::PeerSeat, code: &str) -> String { p.cliff(code) }
const CHAT: &str = "SlurpSession:babyseat:rosie";
const NOTES: &str = "SlurpSession:babyseat:rosie-notes";

fn seat(dir: &std::path::Path, db: &std::path::Path) -> common::PeerSeat {
    let peer = common::peer_decl("sql", &common::peer_name("old"), "old", &["--db", db.to_str().unwrap(), "--mode", "ro"]);
    let p = common::start_peer_seat_with(dir, vec![peer], &[], &["membrane/apps/babyslurp.c1f"]);
    p.peers_up("old");
    p
}
fn go(p: &common::PeerSeat, n: u32) {
    if n == 1 { p.write("Slurp:babyseat:rosie", "ns", json!("old")); p.write("Slurp:babyseat:rosie", "batch", json!(3)); }
    p.write("Slurp:babyseat:rosie", "go", json!(n));
}
fn wait_turns(p: &common::PeerSeat, session: &str, n: usize) {
    common::wait_for(&format!("{n} turns of {session}"), common::WAIT, || if p.read(session, "turns").trim_matches('"') == n.to_string() { Some(()) } else { None });
}
fn texts(p: &common::PeerSeat, session: &str) -> Vec<String> {
    let r = q(p, &format!("[${{m}}['role'] + ': ' + str(${{m}}['text']) for m in ${{'{session}'}}['members']]"));
    serde_json::from_str(&r).unwrap_or_else(|_| panic!("not a list: {r}"))
}

#[test]
fn both_old_shapes_become_turns_in_order_and_the_notes_come_across() {
    let dir = tmp("a"); let db = dir.join("old-seat.sqlite");
    old_store(&db);
    let p = seat(&dir, &db);
    go(&p, 1);
    wait_turns(&p, CHAT, 7);
    std::thread::sleep(std::time::Duration::from_secs(4));   // a page is a beat: let any further turn come
    assert_eq!(p.read(CHAT, "turns").trim_matches('"'), "7", "no turn more than the seven");
    assert_eq!(texts(&p, CHAT), ["person: old hello", "seat: old reply", "person: and then", "person: new person message", "seat: new seat reply", "person: migrated question", "seat: migrated answer"]);
    assert_eq!(q(&p, &format!("${{'{CHAT}'}}['members'][1]")).trim_matches('"'), format!("SlurpTurn:babyseat:rosie:100000-1:r"));
    let t2 = "SlurpTurn:babyseat:rosie:100000-1:r";
    assert_eq!((p.read(t2, "prev").trim_matches('"').to_string(), p.read(t2, "next").trim_matches('"').to_string(), p.read(t2, "at")), ("SlurpTurn:babyseat:rosie:100000-1".to_string(), "SlurpTurn:babyseat:rosie:200000-2".to_string(), "150.0".to_string()));
    wait_turns(&p, NOTES, 2);
    assert_eq!(texts(&p, NOTES), ["note: remember the milk", "note: the second note"]);
    // what is not the chat or a note is not read: another chat, settings, the journal
    let all = q(&p, "[e.eid for e in instances('SlurpTurn')]");
    assert!(!all.contains("500000-9"), "{all}");
    assert_eq!(p.read(CHAT, "title").trim_matches('"'), "old hello");
}

#[test]
fn the_old_store_is_never_touched_and_a_second_slurp_writes_nothing() {
    let dir = tmp("b"); let db = dir.join("old-seat.sqlite");
    old_store(&db);
    let bytes = std::fs::read(&db).unwrap(); let mtime = std::fs::metadata(&db).unwrap().modified().unwrap();
    let p = seat(&dir, &db);
    go(&p, 1);
    wait_turns(&p, CHAT, 7); wait_turns(&p, NOTES, 2);
    let t = "SlurpTurn:babyseat:rosie:300000-3";
    let (u0, n0) = (p.read(t, "updated"), q(&p, "len(instances('SlurpTurn'))"));
    std::thread::sleep(std::time::Duration::from_millis(1500));
    go(&p, 2);
    std::thread::sleep(std::time::Duration::from_secs(4));
    assert_eq!((p.read(t, "updated"), q(&p, "len(instances('SlurpTurn'))")), (u0, n0), "a second slurp wrote nothing");
    assert_eq!(p.read(CHAT, "turns").trim_matches('"'), "7");
    assert!(std::fs::read(&db).unwrap() == bytes, "the old store's bytes changed");
    assert_eq!(std::fs::metadata(&db).unwrap().modified().unwrap(), mtime, "the old store was written");
    assert!(!db.with_extension("sqlite-wal").exists() && !dir.join("old-seat.sqlite-wal").exists(), "no WAL beside the old store");
    drop(p);
    assert!(std::fs::read(&db).unwrap() == bytes, "the old store's bytes changed after the seat went");
}

#[test]
fn a_message_added_to_the_old_chat_later_is_the_only_new_turn() {
    let dir = tmp("c"); let db = dir.join("old-seat.sqlite");
    old_store(&db);
    // the peer opens the file immutable and must not see a change while it runs, so the change is made before the peer's second start: a seat is slurped when it has stopped
    let p = seat(&dir, &db);
    go(&p, 1);
    wait_turns(&p, CHAT, 7);
    drop(p);
    {
        let c = rusqlite::Connection::open(&db).unwrap();
        c.execute("INSERT INTO c_field (k, body) VALUES (?1, ?2)", (format!("{M}600000-7"), json!({"cls": "Chat", "props": {"text": "one more", "at": 600.0, "parents": ["cls:chat", "cls:chatmessage"]}}).to_string())).unwrap();
    }
    let p = seat(&dir, &db);
    go(&p, 2);
    wait_turns(&p, CHAT, 8);
    assert_eq!(texts(&p, CHAT).last().unwrap(), "person: one more");
    assert_eq!(p.read("SlurpTurn:babyseat:rosie:600000-7", "prev").trim_matches('"'), "SlurpTurn:babyseat:rosie:450000-p");
}

#[test]
fn a_secret_in_an_old_message_is_masked_too() {
    let dir = tmp("d"); let db = dir.join("old-seat.sqlite");
    old_store(&db);
    { let c = rusqlite::Connection::open(&db).unwrap();
      c.execute("INSERT INTO c_field (k, body) VALUES (?1, ?2)", (format!("{M}700000-8"), json!({"cls": "Chat", "props": {"text": "use ghp_abcdefghijklmnopqrstuvwxyz0123456789 for it", "at": 700.0, "parents": ["cls:chat", "cls:chatmessage"]}}).to_string())).unwrap(); }
    let p = seat(&dir, &db);
    go(&p, 1);
    wait_turns(&p, CHAT, 8);
    let t = p.read("SlurpTurn:babyseat:rosie:700000-8", "text");
    assert!(t.contains("use ***") && !t.contains("ghp_abcdefgh"), "{t}");
}

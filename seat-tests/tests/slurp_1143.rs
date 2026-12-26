//! babyslurp, the Claude Code adapter (docs/babyslurp.md, `membrane/apps/babyslurp.c1f`, #1143): sessions on disk (synthetic fixtures, invented content) become sessions and turns in the graph,
//! in order and linked; a second slurp writes nothing, an appended line adds one turn, a rewritten file starts again, secrets are masked, thinking is not stored.
mod common;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn text(p: &str) -> String { std::fs::read_to_string(repo().join(p)).unwrap_or_else(|e| panic!("{p}: {e}")) }

/// a host and the store file it writes (what is STORED is what the store file holds: a getter's value, such as a `File:`'s content, is memory only)
struct H { h: Host, db: std::path::PathBuf }
impl std::ops::Deref for H { type Target = Host; fn deref(&self) -> &Host { &self.h } }
fn host() -> H {
    let db = std::env::temp_dir().join(format!("slurp-{}-{}.sqlite3", std::process::id(), common::unique()));
    let mut o = Options::new(Some(db.to_string_lossy().to_string()));
    o.effects = true;
    let h = Host::open(o).unwrap();
    for (n, p) in [("entity", "membrane/packs/entity.c1f"), ("boot", "membrane/packs/boot.c1f"), ("door", "membrane/packs/door.c1f"), ("semtext", "membrane/packs/semtext.c1f"), ("fs", "membrane/packs/fs.c1f"),
        ("slurp", "membrane/apps/babyslurp.c1f/slurp.c1f"), ("slurp_claude", "membrane/apps/babyslurp.c1f/slurp_claude.c1f")] {
        h.load_pack(n, &text(p)).unwrap_or_else(|e| panic!("pack {n}: {e}"));
    }
    h.rebuild();
    H { h, db }
}
fn until(h: &Host, what: &str, f: impl Fn() -> bool) {
    for _ in 0..1500 { h.tick(); h.pump(); if f() { return; } std::thread::sleep(std::time::Duration::from_millis(10)); }
    panic!("timed out waiting for {what}");
}
fn settle(h: &Host) { for _ in 0..60 { h.tick(); h.pump(); std::thread::sleep(std::time::Duration::from_millis(10)); } }

/// a projects folder with one project and the lines of one session file
struct Fix { root: std::path::PathBuf, file: std::path::PathBuf }
fn fix(lines: &[J]) -> Fix {
    let root = std::env::temp_dir().join(format!("slurp-fix-{}-{}", std::process::id(), common::unique())).canonicalize_or();
    let d = root.join("-work-demo");
    std::fs::create_dir_all(&d).unwrap();
    let file = d.join("11111111-aaaa-bbbb-cccc-000000000001.jsonl");
    let f = Fix { root, file };
    f.write(lines);
    f
}
trait Canon { fn canonicalize_or(self) -> std::path::PathBuf; }
impl Canon for std::path::PathBuf { fn canonicalize_or(self) -> std::path::PathBuf { std::fs::create_dir_all(&self).unwrap(); self.canonicalize().unwrap() } }
impl Fix {
    fn write(&self, lines: &[J]) { std::fs::write(&self.file, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap(); }
    fn append(&self, lines: &[J]) { use std::io::Write; let mut f = std::fs::OpenOptions::new().append(true).open(&self.file).unwrap(); for l in lines { writeln!(f, "{l}").unwrap(); } }
}
fn msg(kind: &str, uuid: &str, secs: u32, content: J) -> J {
    json!({"type": kind, "uuid": uuid, "timestamp": format!("2026-12-01T10:00:{secs:02}.000Z"), "cwd": "/work/demo", "gitBranch": "main", "sessionId": "11111111-aaaa-bbbb-cccc-000000000001", "message": {"role": kind, "content": content}})
}
const SECRET_KEY: &str = "sk-abcdefghijklmnopqrstuvwxyz0123456789";
fn session_lines() -> Vec<J> {
    vec![
        msg("user", "u1", 1, json!("please add a flag to the parser")),
        msg("assistant", "a0", 2, json!([{"type": "thinking", "thinking": "THINKING-MARKER-9137 the user wants a flag"}])),
        msg("assistant", "a1", 3, json!([{"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "grep -n flag src/parser.rs"}}])),
        msg("user", "u2", 4, json!([{"type": "tool_result", "tool_use_id": "t1", "content": format!("{}{}", "line of output ".repeat(30), "END-OF-LONG-RESULT")}])),
        msg("assistant", "a2", 5, json!([{"type": "text", "text": format!("Done. For the record the key was {SECRET_KEY} and export API_KEY=hunter2hunter2 and Authorization: Bearer abcdefgh12345678 was used.")}])),
        json!({"type": "system", "uuid": "s1", "timestamp": "2026-12-01T10:00:06.000Z", "content": "SYSTEM-LINE-MARKER"}),
        json!({"type": "summary", "summary": "SUMMARY-LINE-MARKER", "leafUuid": "x"}),
        {let mut m = msg("user", "m1", 7, json!("META-LINE-MARKER")); m["isMeta"] = json!(true); m},
    ]
}
const SESSION: &str = "SlurpSession:claude-code:11111111-aaaa-bbbb-cccc-000000000001";
fn turn(n: &str) -> String { format!("SlurpTurn:claude-code:11111111-aaaa-bbbb-cccc-000000000001:{n}") }
fn source(h: &Host, f: &Fix, extra: J) {
    let mut p = Map::new();
    p.insert("root".into(), json!(f.root.to_string_lossy()));
    for (k, v) in extra.as_object().unwrap() { p.insert(k.clone(), v.clone()); }
    h.born("Slurp:claude-code", "Slurp", p, "person");
    h.pump();
}
fn go(h: &Host, n: u32) { h.write("Slurp:claude-code", "go", json!(n), "person"); h.pump(); }
fn count(h: &Host) -> f64 { h.get(SESSION, "turns").as_f64().unwrap_or(0.0) }
/// every row of the store file, rows and journal, as one text
fn all_text(h: &H) -> String {
    let c = rusqlite::Connection::open_with_flags(&h.db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let mut out = String::new();
    let tables: Vec<String> = c.prepare("SELECT name FROM sqlite_master WHERE type = 'table'").unwrap().query_map([], |r| r.get(0)).unwrap().filter_map(|r| r.ok()).collect();
    for t in tables {
        let mut st = c.prepare(&format!("SELECT * FROM \"{t}\"")).unwrap();
        let n = st.column_count();
        let mut rows = st.query([]).unwrap();
        while let Some(r) = rows.next().unwrap() { for i in 0..n { if let Ok(v) = r.get::<_, rusqlite::types::Value>(i) { out.push_str(&format!("{v:?} ")); } } out.push('\n'); }
    }
    out
}

#[test]
fn nothing_is_read_until_go_is_written() {
    let h = host(); let f = fix(&session_lines());
    source(&h, &f, json!({}));
    settle(&h);
    assert!(!h.snapshot().keys().any(|k| k.contains("SlurpSession:")), "no session before go");
}

#[test]
fn a_session_file_becomes_a_session_with_its_turns_in_order_and_linked() {
    let h = host(); let f = fix(&session_lines());
    source(&h, &f, json!({}));
    go(&h, 1);
    until(&h, "four turns", || count(&h) == 4.0);
    // thinking-only, system, summary and meta lines make no turn: user, tool call, tool result, assistant text
    let (t1, t2, t3, t4) = (turn("u1"), turn("a1"), turn("u2"), turn("a2"));
    for (t, n, role) in [(&t1, 1, "user"), (&t2, 2, "assistant"), (&t3, 3, "tool"), (&t4, 4, "assistant")] {
        assert_eq!((h.get(t, "n").as_f64(), h.get(t, "role")), (Some(n as f64), json!(role)), "{t}");
    }
    assert_eq!(h.get(&t1, "text"), json!("please add a flag to the parser"));
    assert_eq!(h.get(&t2, "text"), json!("tool: Bash grep -n flag src/parser.rs"));
    let r = h.get(&t3, "text"); let r = r.as_str().unwrap();
    assert!(r.starts_with("result: line of output "), "{r}");
    assert_eq!(r.len(), "result: ".len() + 300, "a result is cut to 300 characters");
    assert!(!r.contains("END-OF-LONG-RESULT"));
    assert_eq!((h.get(&t1, "prev"), h.get(&t1, "next")), (J::Null, json!(t2)));
    assert_eq!((h.get(&t2, "prev"), h.get(&t2, "next")), (json!(t1), json!(t3)));
    assert_eq!((h.get(&t4, "prev"), h.get(&t4, "next")), (json!(t3), J::Null));
    assert_eq!(h.get(&t1, "at").as_f64(), Some(1_796_119_201.0), "the line's own time");
    assert_eq!(h.get(SESSION, "members"), json!([t1, t2, t3, t4]));
    assert_eq!((h.get(SESSION, "title"), h.get(SESSION, "cwd"), h.get(SESSION, "branch"), h.get(SESSION, "project")), (json!("please add a flag to the parser"), json!("/work/demo"), json!("main"), json!("-work-demo")));
    assert_eq!((h.get(SESSION, "started").as_f64(), h.get(SESSION, "ended").as_f64()), (Some(1_796_119_201.0), Some(1_796_119_205.0)));
    // the text is a SemText, the way recall reads text
    assert!(h.snapshot().contains_key(&format!("SlurpBody:claude-code:11111111-aaaa-bbbb-cccc-000000000001:u1")), "the body is its own SemText entity");
}

#[test]
fn thinking_system_summary_and_meta_lines_are_not_stored_anywhere() {
    let h = host(); let f = fix(&session_lines());
    source(&h, &f, json!({}));
    go(&h, 1);
    until(&h, "four turns", || count(&h) == 4.0);
    settle(&h);
    let all = all_text(&h);
    for m in ["THINKING-MARKER-9137", "SYSTEM-LINE-MARKER", "SUMMARY-LINE-MARKER", "META-LINE-MARKER"] { assert!(!all.contains(m), "{m} was stored"); }
}

#[test]
fn secrets_are_masked_before_anything_is_stored() {
    let h = host(); let f = fix(&session_lines());
    source(&h, &f, json!({}));
    go(&h, 1);
    until(&h, "four turns", || count(&h) == 4.0);
    settle(&h);
    let all = all_text(&h);
    assert!(all.contains("please add a flag to the parser"), "control: what is stored is found by this very search");
    for s in [SECRET_KEY, "hunter2hunter2", "abcdefgh12345678", "abcdefghijklmnopqrstuvwxyz0123"] { assert!(!all.contains(s), "{s} was stored"); }
    let t = h.get(&turn("a2"), "text"); let t = t.as_str().unwrap().to_string();
    assert!(t.contains("the key was ***") && t.contains("API_KEY=***") && t.contains("Bearer ***"), "{t}");
    assert!(t.starts_with("Done. For the record"), "the rest of the text stays: {t}");
}

#[test]
fn a_private_key_block_is_masked() {
    let pem = "-----BEGIN RSA PRIVATE KEY-----\nMIIEpAIBAAKCAQEAxyzxyzxyzxyzxyzxyzxyz\nQWERTYUIOPASDFGHJKLZXCVBNM1234567890\n-----END RSA PRIVATE KEY-----";
    let h = host(); let f = fix(&[msg("user", "k1", 1, json!(format!("my file:\n{pem}\nthanks")))]);
    source(&h, &f, json!({}));
    go(&h, 1);
    until(&h, "a turn", || count(&h) == 1.0);
    settle(&h);
    let all = all_text(&h);
    assert!(!all.contains("MIIEpAIBAAKCAQEAxyz") && !all.contains("QWERTYUIOPASDFGHJKLZXCVBNM"), "the key body was stored");
    let t = h.get(&turn("k1"), "text"); let t = t.as_str().unwrap();
    assert!(t.starts_with("my file:") && t.ends_with("thanks") && t.contains("***"), "{t}");
}

#[test]
fn a_second_slurp_writes_nothing_new() {
    let h = host(); let f = fix(&session_lines());
    source(&h, &f, json!({}));
    go(&h, 1);
    until(&h, "four turns", || count(&h) == 4.0);
    settle(&h);
    let before = h.snapshot().len();
    let stamp = |h: &Host| (h.get(SESSION, "updated").as_f64(), h.get(&turn("a2"), "updated").as_f64(), h.get(&turn("u1"), "updated").as_f64());
    let s0 = stamp(&h);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    go(&h, 2);
    settle(&h);
    assert_eq!((h.snapshot().len(), count(&h)), (before, 4.0));
    assert_eq!(stamp(&h), s0, "no entity of the session was written again");
}

#[test]
fn an_appended_line_adds_one_turn() {
    let h = host(); let f = fix(&session_lines());
    source(&h, &f, json!({}));
    go(&h, 1);
    until(&h, "four turns", || count(&h) == 4.0);
    f.append(&[msg("user", "u9", 20, json!("and add a test"))]);
    go(&h, 2);
    until(&h, "five turns", || count(&h) == 5.0);
    let t = turn("u9");
    assert_eq!((h.get(&t, "n").as_f64(), h.get(&t, "text"), h.get(&t, "prev")), (Some(5.0), json!("and add a test"), json!(turn("a2"))));
    assert_eq!(h.get(&turn("a2"), "next"), json!(t));
}

#[test]
fn a_line_still_being_written_waits_for_its_newline() {
    use std::io::Write;
    let h = host(); let f = fix(&session_lines());
    let half = msg("user", "u7", 30, json!("half written")).to_string();
    { let mut o = std::fs::OpenOptions::new().append(true).open(&f.file).unwrap(); write!(o, "{}", &half[..half.len() / 2]).unwrap(); }
    source(&h, &f, json!({}));
    go(&h, 1);
    until(&h, "four turns", || count(&h) == 4.0);
    settle(&h);
    assert_eq!(count(&h), 4.0, "the half line is not read");
    { let mut o = std::fs::OpenOptions::new().append(true).open(&f.file).unwrap(); writeln!(o, "{}", &half[half.len() / 2..]).unwrap(); }
    go(&h, 2);
    until(&h, "five turns", || count(&h) == 5.0);
    assert_eq!(h.get(&turn("u7"), "text"), json!("half written"));
}

#[test]
fn a_rewritten_file_starts_the_session_again() {
    let h = host(); let f = fix(&session_lines());
    source(&h, &f, json!({}));
    go(&h, 1);
    until(&h, "four turns", || count(&h) == 4.0);
    f.write(&[msg("user", "n1", 1, json!("a new beginning")), msg("assistant", "n2", 2, json!("a fresh answer"))]);
    go(&h, 2);
    until(&h, "two turns", || count(&h) == 2.0 && h.get(&turn("n2"), "n").as_f64() == Some(2.0));
    settle(&h);
    assert_eq!(h.get(SESSION, "members"), json!([turn("n1"), turn("n2")]));
    assert!(!h.snapshot().keys().any(|k| k.ends_with(":u1") || k.ends_with(":a2")), "the old turns are gone");
    assert_eq!(h.get(SESSION, "title"), json!("a new beginning"));
}

#[test]
fn a_long_session_is_read_in_rounds_of_the_batch_size() {
    let lines: Vec<J> = (0..50).map(|i| msg(if i % 2 == 0 { "user" } else { "assistant" }, &format!("l{i}"), (i % 60) as u32, json!(format!("line number {i}")))).collect();
    let h = host(); let f = fix(&lines);
    source(&h, &f, json!({"batch": 7}));
    go(&h, 1);
    until(&h, "fifty turns", || count(&h) == 50.0);
    settle(&h);
    assert_eq!((h.get(&turn("l0"), "n").as_f64(), h.get(&turn("l49"), "n").as_f64(), h.get(&turn("l49"), "prev")), (Some(1.0), Some(50.0), json!(turn("l48"))));
    assert_eq!(h.get(SESSION, "members").as_array().unwrap().len(), 50);
}

/// a session of `n` lines (a user line and an assistant line in turn) of about `pad` bytes each, with a two-byte character in every text so a byte offset and a character count differ
fn big_lines(n: usize, pad: usize) -> Vec<J> {
    (0..n).map(|i| msg(if i % 2 == 0 { "user" } else { "assistant" }, &format!("b{i}"), (i % 60) as u32, json!(format!("n{i} \u{e9}{}", "x".repeat(pad))))).collect()
}

#[test]
fn a_session_over_the_window_is_read_in_ranges_and_never_whole() {
    let lines = big_lines(3000, 1500);                          // about 5 MB, a window of 200 KB: the file is read in 25 or more ranges
    let h = host(); let f = fix(&lines);
    assert!(std::fs::metadata(&f.file).unwrap().len() > 4_000_000);
    source(&h, &f, json!({"batch": 400, "window": 200000}));
    go(&h, 1);
    until(&h, "3000 turns", || count(&h) == 3000.0);
    settle(&h);
    assert_eq!(h.get(SESSION, "members").as_array().unwrap().len(), 3000);
    assert_eq!((h.get(&turn("b0"), "n").as_f64(), h.get(&turn("b2999"), "n").as_f64()), (Some(1.0), Some(3000.0)));
    assert_eq!(h.get(SESSION, "pos").as_u64(), Some(std::fs::metadata(&f.file).unwrap().len()), "pos is the number of BYTES taken");
    assert!(h.get(&turn("b1500"), "text").as_str().unwrap().starts_with("n1500 \u{e9}x"), "a line at a range's edge is whole");
    f.append(&big_lines(3001, 10)[3000..]);                     // an appended line adds one turn, read from the byte after the last
    go(&h, 2);
    until(&h, "3001 turns", || count(&h) == 3001.0);
}

#[test]
fn a_line_longer_than_the_window_is_read_whole() {
    let mut lines = big_lines(3, 10);
    lines.push(msg("user", "huge", 9, json!(format!("start {} end-of-the-huge-line", "y".repeat(300000)))));
    lines.extend(big_lines(5, 10).into_iter().map(|mut l| { l["uuid"] = json!(format!("after-{}", l["uuid"].as_str().unwrap())); l }));
    let h = host(); let f = fix(&lines);
    source(&h, &f, json!({"window": 50000}));
    go(&h, 1);
    until(&h, "nine turns", || count(&h) == 9.0);
    assert!(h.get(&turn("huge"), "text").as_str().unwrap().starts_with("start yyy"), "the line came whole through a window that is smaller than it");
}

#[test]
fn projects_limits_which_folders_are_read() {
    let h = host(); let f = fix(&session_lines());
    source(&h, &f, json!({"projects": ["-other"]}));
    go(&h, 1);
    settle(&h);
    assert!(!h.snapshot().keys().any(|k| k.starts_with("SlurpSession:")), "the folder is not in `projects`");
}

#[test]
fn the_app_has_its_help_page_and_the_docs_list_it() {
    assert!(text("membrane/apps/babyslurp.c1f/help/babyslurp.md").contains("Help:babyslurp"));
    assert!(text("docs/README.md").contains("babyslurp.md"));
}

#[test]
fn a_round_of_fat_lines_stays_inside_the_step_budget() {
    // 20 lines, 4 times the default batch of 600 words each, every one naming a token, so the masking scan runs on all of it
    let fat = |i: usize| format!("token notes {}", (0..600).map(|w| format!("word{}", (w * 7 + i) % 97)).collect::<Vec<_>>().join(" "));
    let lines: Vec<J> = (0..20).map(|i| msg(if i % 2 == 0 { "user" } else { "assistant" }, &format!("f{i}"), i as u32, json!(fat(i)))).collect();
    let h = host(); let f = fix(&lines);
    source(&h, &f, json!({}));
    go(&h, 1);
    until(&h, "twenty turns", || count(&h) == 20.0);
    assert!(h.get(SESSION, "failed").is_null(), "{:?}", h.get(SESSION, "failed"));
}

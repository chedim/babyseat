//! The field view's feed (#1143): `GET /ui/fieldvm/active?m=<n>` answers the `m` most recently ACTIVE entities (by the `updated` column), the hidden classes left out,
//! each with the owner it sits under (the eid's colon prefix) when that owner is in the window too. It reads COLUMNS of `c_field` (`k`, `cls`, `updated`) and never a body,
//! so an entity nobody loaded stays unloaded (the route is described in the header of membrane/packs/door_fieldvm.c1f). The seat is the shipped one (barest.packs + the app), no real `claude`, an ephemeral port.
#![cfg(feature = "bin")]
mod common;

use serde_json::{json, Value as J};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

fn cliffvm_bin() -> &'static str { common::bin("cliffvm") }
struct Run { child: Child, _lines: Receiver<String>, port: u16 }
impl Drop for Run {
    // SIGTERM first and wait for the seat to leave on its own: a SIGKILL right after a write can beat the store's flush and the restart then misses the last write (the flaky
    // `the_entity_route_lists_one_entitys_class...`); only a seat that ignores the TERM for 10 s is killed.
    fn drop(&mut self) {
        let _ = std::process::Command::new("kill").arg("-TERM").arg(self.child.id().to_string()).status();
        for _ in 0..200 { if matches!(self.child.try_wait(), Ok(Some(_))) { return; } std::thread::sleep(std::time::Duration::from_millis(50)); }
        let _ = self.child.kill(); let _ = self.child.wait();
    }
}

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn tmp(tag: &str) -> std::path::PathBuf {
    let n = common::unique();
    let d = std::env::temp_dir().join(format!("cliffvm-active-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}
/// a start on a store another seat has just left can meet its lock for a moment ("database is locked"): try again
fn start(dir: &std::path::Path, facts: &[&str]) -> Run {
    for _ in 0..4 { if let Some(r) = try_start(dir, facts) { return r; } std::thread::sleep(Duration::from_millis(500)); }
    try_start(dir, facts).unwrap_or_else(|| panic!("the door came up: {}", std::fs::read_to_string(dir.join("err.log")).unwrap_or_default()))
}
fn try_start(dir: &std::path::Path, facts: &[&str]) -> Option<Run> {
    let r = repo();
    let list = std::fs::read_to_string(r.join("membrane/apps/barest.packs")).unwrap();
    let packs: Vec<String> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(|n| r.join(format!("membrane/packs/{n}.c1f")).to_string_lossy().to_string()).collect();
    let mut cmd = Command::new(cliffvm_bin());
    cmd.current_dir(dir).arg("run").args(packs).arg(r.join("membrane/apps/barest.c1f")).args(["--store", dir.join("seat.sqlite").to_str().unwrap(), "--port", "0"]);
    for f in facts { cmd.arg("--fact").arg(f); }
    let mut child = cmd.stdout(Stdio::piped()).stderr(std::fs::File::create(dir.join("err.log")).unwrap()).spawn().unwrap();
    let out = child.stdout.take().unwrap();
    let (tx, rx) = channel();
    std::thread::spawn(move || for l in BufReader::new(out).lines().map_while(Result::ok) { if tx.send(l).is_err() { break; } });
    let line = rx.recv_timeout(Duration::from_secs(120)).ok()?;
    let port: u16 = line.rsplit(':').next().unwrap().trim().parse().unwrap();
    Some(Run { child, _lines: rx, port })
}
fn http(port: u16, method: &str, path: &str, body: &str) -> (u16, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    s.write_all(format!("{method} {path} HTTP/1.1\r\nHost: t\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).unwrap();
    let mut out = vec![]; let _ = s.read_to_end(&mut out);
    let text = String::from_utf8_lossy(&out).to_string();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    (head.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0), body.to_string())
}
fn call(port: u16, tool: &str, args: J) -> String {
    let (st, body) = http(port, "POST", "/mcp", &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": args}}).to_string());
    assert_eq!(st, 200, "{body}");
    let r: J = serde_json::from_str(&body).unwrap();
    r["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{r}")).to_string()
}
fn put(port: u16, eid: &str) { call(port, "entity_write", json!({"spec": eid, "prop": "n", "value": 1})); std::thread::sleep(Duration::from_millis(30)); }
fn active(port: u16, q: &str) -> (u16, J) { let (s, b) = http(port, "GET", &format!("/ui/fieldvm/active{q}"), ""); (s, serde_json::from_str(&b).unwrap_or(J::Null)) }
fn ids(a: &J) -> Vec<String> { a["nodes"].as_array().unwrap().iter().map(|n| n["id"].as_str().unwrap().to_string()).collect() }

/// a store with entities written one after another (so `updated` grows), the seat stopped and started again on it with the warm boot off: nothing is loaded
fn store() -> std::path::PathBuf {
    let dir = tmp("s");
    let run = start(&dir, &[]);
    for e in ["Zed:a", "Message:1", "Zed:a:note", "Span:1", "Zed:b", "SemText:1", "Zed:c", "Zed:c:x", "Zed:d", "Chat:message:7", "Chat:message:7:body", "Chat:main", "membrane::Chat:message:9", "membrane::Chat:message:9:turn:tool:toolu_x", "membrane::Chat:main", "membrane::Chat:session:ses_1", "other::Chat:message:3", "Chat:session:ses_2", "Keep:a::b"] { put(run.port, e); }
    std::thread::sleep(Duration::from_millis(300));
    drop(run);
    dir
}

/// `?m=4` and the later `?m=100` are two answers at two instants, and the seat's own background entities (Embed:queue, Legacy:seat, Stats:eval ...) are written between them, so the first four of
/// the second need not be the first answer's four. What holds at any instant: the four are newest first, and every row of the later answer that is left out of the four is either not newer than the
/// oldest of the four or has been written since (it is not one of this test's own, untouched `Zed:` rows).
fn newest_four_hold(a: &J, all: &J) {
    let rows = |x: &J| x["nodes"].as_array().unwrap().iter().map(|n| (n["id"].as_str().unwrap().to_string(), n["updated"].as_f64().unwrap())).collect::<Vec<_>>();
    let (four, later) = (rows(a), rows(all));
    assert_eq!(four.len(), 4, "{a}");
    assert!(four.windows(2).all(|w| w[0].1 >= w[1].1), "newest first: {a}");
    let oldest = four.iter().map(|r| r.1).fold(f64::MAX, f64::min);
    for (id, u) in &later {
        if !four.iter().any(|r| &r.0 == id) { assert!(*u <= oldest || !id.starts_with("Zed:"), "{id} ({u}) is newer than the four and was not written since: {a} / {all}"); }
    }
}

#[test]
fn a_write_between_the_two_reads_does_not_break_the_newest_four_check() {
    let dir = store();
    let run = start(&dir, &["warm_rows=0"]);
    let (_, a) = active(run.port, "?m=4");
    put(run.port, "Env:bg"); // what the seat's background entities do between the two requests
    let (_, all) = active(run.port, "?m=100");
    // the write is recent: it comes before every row this test left untouched (a background entity of the seat, such as the components scan's Command, may have been written after it)
    let order = ids(&all);
    let at = order.iter().position(|x| x == "Env:bg").unwrap_or_else(|| panic!("Env:bg is listed: {all}"));
    assert!(order.iter().enumerate().all(|(i, x)| !x.starts_with("Zed:") || i > at), "Env:bg is newer than the untouched Zed rows: {all}");
    newest_four_hold(&a, &all);
}

#[test]
fn the_active_route_answers_the_newest_entities_with_the_hidden_classes_left_out() {
    let dir = store();
    let run = start(&dir, &["warm_rows=0"]);
    // no `m`: the window is the setting `map.window` (default 150); an `m` that is named but is not a number of at least 1 is still refused
    let (st, d) = active(run.port, "");
    assert_eq!((st, d["m"].clone()), (200, json!(150)), "{d}");
    assert_eq!(active(run.port, "?m=0").0, 400);
    assert!(!ids(&d).iter().any(|i| i.starts_with("Setting:")), "the settings are hidden by default: {:?}", ids(&d));
    let (st, a) = active(run.port, "?m=4");
    assert_eq!(st, 200, "{a}");
    // the four newest of the classes that are not hidden by default (Message, SemText, Span, Request, DomNode, View, Fetch, Setting), newest first (the boot's own entities are among them)
    let (_, all) = active(run.port, "?m=100");
    let all_ids = ids(&all);
    newest_four_hold(&a, &all);
    let upd: Vec<f64> = a["nodes"].as_array().unwrap().iter().map(|n| n["updated"].as_f64().unwrap()).collect();
    assert!(upd.windows(2).all(|w| w[0] >= w[1]), "newest first: {upd:?}");
    let zed: Vec<&String> = all_ids.iter().filter(|i| i.starts_with("Zed:")).collect();
    assert_eq!(zed, ["Zed:d", "Zed:c:x", "Zed:c", "Zed:b", "Zed:a:note", "Zed:a"], "{all}");
    // each row: cls, updated, and the owner when the owner is in the window too
    let by = |id: &str| all["nodes"].as_array().unwrap().iter().find(|n| n["id"] == id).unwrap().clone();
    assert_eq!(by("Zed:c:x")["parent"], json!("Zed:c"), "{all}");
    assert_eq!(by("Zed:c")["parent"], J::Null);
    assert_eq!(by("Zed:c")["cls"], json!("Zed"));
    // a window that cuts the owner off names no owner
    let (_, cut) = active(run.port, &format!("?m={}", all_ids.iter().position(|i| i == "Zed:c").unwrap()));
    assert!(ids(&cut).contains(&"Zed:c:x".to_string()) && !ids(&cut).contains(&"Zed:c".to_string()), "{cut}");
    let x = cut["nodes"].as_array().unwrap().iter().find(|n| n["id"] == "Zed:c:x").unwrap().clone();
    assert_eq!(x["parent"], J::Null, "{cut}");
    // the whole count of the not-hidden entities, so the view can say "4 of N"
    assert_eq!(a["n_total"].as_i64().unwrap() >= 6, true, "{a}");
    let a = all;
    let got = ids(&a);
    assert!(got.contains(&"Zed:a".to_string()) && got.contains(&"Zed:a:note".to_string()), "{a}");
    assert!(!got.iter().any(|i| i.starts_with("Message:") || i.starts_with("SemText:") || i.starts_with("Span:")), "hidden by default: {a}");
    let note = a["nodes"].as_array().unwrap().iter().find(|n| n["id"] == "Zed:a:note").unwrap().clone();
    assert_eq!(note["parent"], json!("Zed:a"), "{a}");
    // the route read columns only: nothing it listed was loaded into the engine
    assert_eq!(call(run.port, "run_cliff", json!({"code": "len(instances('Zed'))"})), "0", "an entity the view lists stays unloaded");
}

#[test]
fn the_hidden_classes_are_a_launch_fact() {
    let dir = store();
    // the fact names the classes (a JSON list): SemText is shown, Zed is hidden
    let run = start(&dir, &["warm_rows=0", r#"map_hidden=["Zed","Message","Span"]"#]);
    let (st, a) = active(run.port, "?m=100");
    assert_eq!(st, 200, "{a}");
    let got = ids(&a);
    assert!(got.contains(&"SemText:1".to_string()), "SemText shown when the fact does not hide it: {a}");
    assert!(!got.iter().any(|i| i.starts_with("Zed:")), "{a}");
}

#[test]
fn chat_messages_and_their_bodies_are_hidden_by_the_eid_prefix_on_the_k_column() {
    let dir = store();
    let run = start(&dir, &["warm_rows=0"]);
    let (_, a) = active(run.port, "?m=100");
    let got = ids(&a);
    // a chat message and its body have cls = Chat (the eid's class), so the class list cannot hide them: the prefix does
    assert!(!got.iter().any(|i| i.starts_with("Chat:message:")), "{a}");
    // the chat's own header entities are no entity of the field either (operator 11-14): the main chat and the session headers, plain and namespaced
    for gone in ["Chat:main", "Chat:session:ses_2", "membrane::Chat:main", "membrane::Chat:session:ses_1"] { assert!(!got.contains(&gone.to_string()), "{gone} is hidden by default: {a}"); }
    // any leading `<name>::` is a namespace, not just membrane::; a `::` deeper in the eid is not one
    assert!(!got.contains(&"other::Chat:message:3".to_string()), "another namespace too: {a}");
    assert!(got.contains(&"Keep:a::b".to_string()), "a :: inside the eid is not a namespace: {a}");
    // the stored form behind the `membrane::` namespace (the chat packs write it: `membrane::Chat:message:<id>:turn:tool:...`) is hidden by the same prefix; the namespaced chat stays
    assert!(!got.iter().any(|i| i.starts_with("membrane::Chat:message:")), "{a}");
    assert_eq!(a["hidden_prefixes"], json!(["Chat:message:", "Chat:session:", "Chat:main"]), "{a}");
    // n_total leaves them out too
    let n = a["n_total"].as_i64().unwrap();
    let (_, b) = active(run.port, "?m=1");
    assert_eq!(b["n_total"].as_i64().unwrap(), n);
    // reading the active view loads no chat message, body or session header; the main chat's own header `membrane::Chat:main` may be loaded (the banner reads its last turn, and a namespaced id takes its own class since 0.7.61)
    assert_eq!(call(run.port, "run_cliff", json!({"code": "len([x for x in instances('Chat') if x.eid != 'membrane::Chat:main'])"})), "0", "still nothing else loaded");
}

#[test]
fn the_hidden_prefixes_are_a_launch_fact() {
    let dir = store();
    let run = start(&dir, &["warm_rows=0", r#"map_hidden_prefix=["Zed:c"]"#]);
    let (_, a) = active(run.port, "?m=100");
    let got = ids(&a);
    assert!(got.contains(&"Chat:message:7".to_string()), "the fact replaces the default: {a}");
    assert!(!got.iter().any(|i| i.starts_with("Zed:c")), "{a}");
    assert!(got.contains(&"Zed:b".to_string()));
}

#[test]
fn the_edges_route_lists_an_entitys_owner_children_and_refs_from_one_row_and_the_key_column() {
    let dir = tmp("edges");
    let run = start(&dir, &["warm_rows=0"]);
    for e in ["Gr:a", "Gr:a:t1", "Gr:a:t2", "Gr:a:t1:note", "Gr:b"] { put(run.port, e); }
    call(run.port, "entity_write", json!({"spec": "Gr:a:t1", "prop": "link", "value": {"$ref": "Gr:b"}}));
    call(run.port, "entity_write", json!({"spec": "Gr:a:t1", "prop": "gone", "value": {"$ref": "Gr:nowhere"}}));
    drop(run);
    let run = start(&dir, &["warm_rows=0"]);
    let get = |q: &str| { let (s, b) = http(run.port, "GET", &format!("/ui/fieldvm/edges{q}"), ""); (s, serde_json::from_str::<J>(&b).unwrap_or(J::Null)) };
    assert_eq!(get("").0, 400, "no eid, no answer");
    let (st, e) = get("?eid=Gr:a:t1&n=50");
    assert_eq!(st, 200, "{e}");
    assert_eq!(e["eid"], json!("Gr:a:t1"));
    assert_eq!(e["owner"], json!({"id": "Gr:a", "cls": "Gr"}), "{e}");
    let kids: Vec<&str> = e["children"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
    assert_eq!(kids, ["Gr:a:t1:note"], "direct children only: {e}");
    let refs: Vec<&str> = e["refs"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
    assert_eq!(refs, ["Gr:b"], "a $ref to an entity that exists; the dangling one is left out: {e}");
    // the owner has two children; n caps the list
    let (_, a) = get("?eid=Gr:a&n=50");
    assert_eq!(a["owner"], J::Null, "{a}");
    assert_eq!(a["children"].as_array().unwrap().len(), 2, "{a}");
    let (_, a) = get("?eid=Gr:a&n=1");
    assert_eq!(a["children"].as_array().unwrap().len(), 1, "{a}");
    // only the one row's body was read: the other entities stay unloaded
    assert_eq!(call(run.port, "run_cliff", json!({"code": "len(instances('Gr'))"})), "0");
}

#[test]
fn the_entity_route_lists_one_entitys_class_and_properties_from_its_row_and_loads_nothing() {
    let dir = tmp("entityrow");
    let run = start(&dir, &["warm_rows=0"]);
    put(run.port, "Gr:a");
    call(run.port, "entity_write", json!({"spec": "Gr:a", "prop": "note", "value": "hello world"}));
    call(run.port, "entity_write", json!({"spec": "Gr:a", "prop": "n", "value": 7}));
    call(run.port, "entity_write", json!({"spec": "Gr:a", "prop": "link", "value": {"$ref": "Gr:b"}}));
    drop(run);
    let run = start(&dir, &["warm_rows=0"]);
    let get = |q: &str| { let (s, b) = http(run.port, "GET", &format!("/ui/fieldvm/entity{q}"), ""); (s, serde_json::from_str::<J>(&b).unwrap_or(J::Null)) };
    assert_eq!(get("").0, 400, "no eid, no answer");
    assert_eq!(get("?eid=Gr:nowhere").0, 404, "an entity that does not exist");
    let (st, e) = get("?eid=Gr:a");
    assert_eq!(st, 200, "{e}");
    assert_eq!((e["eid"].clone(), e["cls"].clone()), (json!("Gr:a"), json!("Gr")), "{e}");
    let props: std::collections::BTreeMap<String, String> = e["props"].as_array().unwrap().iter().map(|p| (p["k"].as_str().unwrap().to_string(), p["v"].to_string())).collect();
    assert_eq!(props["note"], "\"hello world\"", "{e}");
    assert_eq!(props["n"], "7", "{e}");
    assert!(props["link"].contains("Gr:b") && props["link"].contains("$ref"), "an object value is its JSON text: {e}");
    assert_eq!(call(run.port, "run_cliff", json!({"code": "len(instances('Gr'))"})), "0", "only the one row's body was read");
}

/// The feed is asked for on its own route only (the getters of a Request are eager, so an ungated feed ran its SQL and its `reads` walk of `m` entities for EVERY request: a door write on a
/// seat with a few hundred loaded entities answered `budget exceeded` from `fa_getters`). The VM's own accounting (`Stats:eval`, window 1 s) is the witness: after door writes and no
/// `/ui/fieldvm/active` request, the lifetime top holds no row of `fa_rows`, `fa_total` or `fa_getters`; the route itself still answers.
#[test]
fn a_request_off_the_route_computes_nothing_of_the_feed() {
    let dir = tmp("offroute");
    let run = start(&dir, &["eval_stats_window_s=1"]);
    for i in 0..25 { call(run.port, "entity_write", json!({"spec": format!("Reactor:t{i}"), "prop": "job", "value": "x"})); }
    std::thread::sleep(Duration::from_secs(4));
    for i in 0..6 { call(run.port, "entity_write", json!({"spec": "Zed:b", "prop": "n", "value": i})); }
    std::thread::sleep(Duration::from_secs(3));
    let top: J = serde_json::from_str(&call(run.port, "run_cliff", json!({"code": "str(${'Stats:eval'}['top_total'])"}))).unwrap();
    let feed: Vec<String> = top.as_array().unwrap().iter().filter(|r| r["class"] == "Request" && ["fa_rows", "fa_total", "fa_getters"].contains(&r["prop"].as_str().unwrap())).map(|r| r.to_string()).collect();
    assert!(feed.is_empty(), "a door write ran the feed of /ui/fieldvm/active: {feed:?}");
    let (st, a) = active(run.port, "?m=5");
    assert_eq!(st, 200, "the route itself still answers: {a}");
    assert!(a["nodes"].as_array().unwrap().len() <= 5 && a["getters"].is_array(), "{a}");
}

//! THE CHAT WINDOW IS READ FROM THE STORE, NOT FROM WHAT IS RESIDENT (#1143, docs/messenger.md "The window"): a message is a lazy entity and the engine unloads the coldest
//! ones under memory pressure (docs/cliffvm.md, EAGER UNLOAD); `ordered('Chat', ...)` and `instances('Chat')` list only the resident rows, so a seat that had been up for a while
//! showed an EMPTY chat while every message was in the store. The test writes three messages () into the store of a seat BEFORE it starts
//! (`warm_rows=0`: none is resident, the same state as after an unload), and asks `GET /membrane/chat/messages` and `ChatView:main.msgs`: all three, in order.
#![cfg(all(feature = "bin", unix))]
mod common;

use serde_json::{json, Value as J};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Run { child: Child, dir: std::path::PathBuf, port: u16 }
impl Drop for Run { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait();  } }
fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn call(run: &Run, token: &str, method: &str, path: &str, body: &str) -> (u16, String) {
    for _ in 0..30 { if let Some(a) = try_call(run, token, method, path, body) { return a; } std::thread::sleep(Duration::from_millis(500)); }
    panic!("no HTTP answer to {method} {path}: {}", std::fs::read_to_string(run.dir.join("err.log")).unwrap_or_default())
}
fn try_call(run: &Run, token: &str, method: &str, path: &str, body: &str) -> Option<(u16, String)> {
    let mut s = TcpStream::connect(("127.0.0.1", run.port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(8))).unwrap();
    s.write_all(format!("{method} {path} HTTP/1.1\r\nHost: t\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", token.trim(), body.len()).as_bytes()).unwrap();
    let mut out = vec![]; let _ = s.read_to_end(&mut out);
    let i = out.windows(4).position(|w| w == b"\r\n\r\n")?;
    let status: u16 = String::from_utf8_lossy(&out[..i]).split_whitespace().nth(1).unwrap().parse().unwrap();
    Some((status, String::from_utf8_lossy(&out[i + 4..]).to_string()))
}
fn admin(run: &Run) -> String { std::fs::read_to_string(run.dir.join("admin.token")).unwrap() }
fn clifflet(run: &Run, code: &str) -> String {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "run_cliff", "arguments": {"code": code}}}).to_string();
    let (_, b) = call(run, &admin(run), "POST", "/mcp", &body);
    let r: J = serde_json::from_str(&b).unwrap();
    r["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{r}")).to_string()
}
fn wait<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let t = Instant::now();
    loop { if let Some(v) = f() { return v; } assert!(t.elapsed() < Duration::from_secs(60), "timed out waiting for {what}"); std::thread::sleep(Duration::from_millis(200)); }
}

#[test]
fn the_chat_window_lists_messages_that_were_unloaded() { scenario(false) }

/// THE LIVE BUG (Memo, 2026-12-26): the store holds a few old rows whose id is not a time (`membrane::Chat:main:message:membrane::Chat:main-5558`, a reply of an earlier run, `at` before
/// this run). The store query bounds the key from this run's first millisecond, and as text `m` sorts after every digit, so those rows passed the bound, were newest first BY ID, and sat
/// at the head of `msgs`: the window's sides were read from them, and the person's messages stayed where the head put them. The window is of this run (`at >= since`): they are not in it.
#[test]
fn old_rows_with_a_non_time_id_stay_out_of_the_window() { scenario(true) }

fn scenario(legacy: bool) {
    let dir = std::env::temp_dir().join(format!("cliffvm-chatwin-{}-{}", std::process::id(), common::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    // the messages are of this run (`at` after the seat's start): a minute ahead, ids by the arrival time in milliseconds
    let t0 = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64) + 60_000;
    {
        let db = rusqlite::Connection::open(dir.join("seat.sqlite")).unwrap();
        db.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE c_field (k TEXT PRIMARY KEY, body TEXT NOT NULL); CREATE TABLE c_journal (k TEXT PRIMARY KEY, body TEXT NOT NULL); BEGIN;").unwrap();
        for (i, text) in ["first line", "second line", "third line"].iter().enumerate() {
            let ms = t0 + i as u64 * 10;
            let props = json!({"text": text, "at": ms as f64 / 1000.0, "via": "chat", "parents": ["cls:chat", "cls:chatmessage"]});
            db.execute("INSERT INTO c_field (k, body) VALUES (?1, ?2)", rusqlite::params![format!("membrane::Chat:main:message:{ms}-{:08}", i + 1), json!({"cls": "Chat", "props": props, "writers": {}}).to_string()]).unwrap();
        }
        if legacy {
            for (i, ms) in [1_798_237_570u64, 1_798_237_661].iter().enumerate() {
                let props = json!({"text": "old", "at": *ms as f64, "sent_by": "reactor", "parents": ["cls:chat", "cls:chatmessage"]});
                db.execute("INSERT INTO c_field (k, body) VALUES (?1, ?2)", rusqlite::params![format!("membrane::Chat:main:message:membrane--Chat-main-{}", 5552 + i * 2), json!({"cls": "Chat", "props": props, "writers": {}}).to_string()]).unwrap();
            }
        }
        db.execute_batch("COMMIT").unwrap();
    }
    let r = repo();
    let packs: Vec<String> = std::fs::read_to_string(r.join("membrane/apps/barest.packs")).unwrap().lines().map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#')).map(|n| r.join(format!("membrane/packs/{n}.c1f")).to_string_lossy().to_string()).collect();
    let mut cmd = Command::new(common::bin("cliffvm"));
    cmd.current_dir(&dir).arg("run").args(packs).arg(r.join("membrane/apps/barest.c1f"))
        .args(["--store", dir.join("seat.sqlite").to_str().unwrap(), "--port", "0"]);
    cmd.arg("--fact").arg(format!("door_secret_file={}", dir.join("door.secret").display())).arg("--fact").arg(format!("seat_data_dir={}", dir.display()));
    for f in ["warm_rows=0", "seat_backend=http://127.0.0.1:1", "router_on=false"] { cmd.arg("--fact").arg(f); }
    let mut child = cmd.stdout(Stdio::piped()).stderr(std::fs::File::create(dir.join("err.log")).unwrap()).spawn().unwrap();
    let out = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || for l in BufReader::new(out).lines().map_while(Result::ok) { if tx.send(l).is_err() { break; } });
    let line = rx.recv_timeout(Duration::from_secs(120)).expect("the door came up");
    let port: u16 = line.rsplit(':').next().unwrap().trim().parse().unwrap();
    let run = Run { child, dir: dir.clone(), port };
    let token = wait("the admin token", || std::fs::read_to_string(run.dir.join("admin.token")).ok().filter(|t| !t.trim().is_empty()));
    assert_eq!(clifflet(&run, "len([x for x in instances('Chat') if startswith(x.eid, 'membrane::Chat:main:message:')])").trim(), "0", "no message of the store is resident");
    // one message the ordinary way, so the chat's view exists (the first message makes it); it is the oldest of the four
    let (st, b) = call(&run, &token, "POST", "/membrane/chat/message", &json!({"text": "zeroth line"}).to_string());
    assert_eq!(st, 202, "{b}");
    let (st, body) = call(&run, &token, "GET", "/membrane/chat/messages?limit=10", "");
    assert_eq!(st, 200, "{body}");
    let got: Vec<String> = serde_json::from_str::<J>(&body).unwrap()["messages"].as_array().cloned().unwrap_or_default().iter().map(|m| m["text"].as_str().unwrap_or("").to_string()).collect();
    assert_eq!(got, ["zeroth line", "first line", "second line", "third line"], "the history lists the unloaded messages in order: {body}");
    let msgs = clifflet(&run, "len(${'membrane::ChatView:main'}['msgs'])");
    assert_eq!(msgs.trim(), "4", "ChatView.msgs reads the store, not the resident rows");
    drop(run);
}

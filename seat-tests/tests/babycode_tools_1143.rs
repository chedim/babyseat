//! The BabyCode door tools (#1143, docs/babycode.md, "The agent's door tools"): `teleport`, `set_state`, `chat_read`, `chat_post` (`door_tools.c1f`, `bc_*`).
//! A real seat on the packs; no model is called (the endpoint is a closed port).
#![cfg(feature = "bin")]
mod common;

use serde_json::{json, Value as J};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const PACKS: &[&str] = &["boot.c1f", "fs.c1f", "edit.c1f", "fetch.c1f", "sql.c1f", "store.c1f", "door.c1f", "door_tools.c1f", "semtext.c1f", "mentions.c1f", "router.c1f", "chat.c1f", "llm.c1f"];
struct Run { child: Child, _lines: Receiver<String>, dir: std::path::PathBuf }
impl Drop for Run { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); let _ = std::fs::remove_dir_all(&self.dir); } }

fn seat(tag: &str) -> (Run, u16) {
    let dir = std::env::temp_dir().join(format!("cliffvm-{tag}-{}-{}", std::process::id(), common::unique()));
    let pd = dir.join("packs");
    std::fs::create_dir_all(&pd).unwrap();
    let src = format!("{}/../membrane/packs", env!("CARGO_MANIFEST_DIR"));
    for n in PACKS { std::fs::write(pd.join(n), std::fs::read_to_string(format!("{src}/{n}")).unwrap()).unwrap(); }
    std::fs::write(pd.join("ide.c1f"), std::fs::read_to_string(format!("{}/../membrane/apps/babycode.c1f/ide.c1f", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    std::fs::copy(format!("{}/../membrane/apps/barest.c1f/default_banner.c1f", env!("CARGO_MANIFEST_DIR")), pd.join("default_banner.c1f")).unwrap();
    let entry = json!([{"name": "gpt-fake", "backend": "openai", "base_url": "http://127.0.0.1:1"}]);
    let mut cmd = Command::new(common::bin("cliffvm"));
    cmd.current_dir(&dir)
        .args(["run", pd.join("boot.c1f").to_str().unwrap(), pd.to_str().unwrap(), "--store", dir.join("field.sqlite3").to_str().unwrap(), "--port", "0", "--ui-dir", dir.to_str().unwrap()])
        .args(["--fact", &format!("cloud_models={entry}"), "--fact", "router_on=false", "--fact", "seat_backend=http://127.0.0.1:1",
               "--fact", r#"minds={"loops":"gpt-fake","cortex":"gpt-fake","workers":"gpt-fake","seat_default":"gpt-fake"}"#]);
    let err = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("seat.err")).unwrap();
    let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::from(err)).spawn().unwrap();
    let out = child.stdout.take().unwrap();
    let (tx, rx) = channel();
    std::thread::spawn(move || { for l in BufReader::new(out).lines().map_while(Result::ok) { if tx.send(l).is_err() { break; } } });
    let run = Run { child, _lines: rx, dir };
    let line = run._lines.recv_timeout(Duration::from_secs(30)).expect("the door came up");
    let port: u16 = line.rsplit(':').next().unwrap().trim().parse().unwrap();
    (run, port)
}
fn http(port: u16, body: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    let raw = format!("POST /mcp HTTP/1.1\r\nHost: t\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    s.write_all(raw.as_bytes()).unwrap();
    let mut out = vec![];
    let _ = s.read_to_end(&mut out);
    let i = out.windows(4).position(|w| w == b"\r\n\r\n").expect("an HTTP answer");
    String::from_utf8_lossy(&out[i + 4..]).to_string()
}
fn call(port: u16, tool: &str, args: J) -> (String, bool) {
    let body = http(port, &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": args}}).to_string());
    let r: J = serde_json::from_str(&body).unwrap_or_else(|_| panic!("{body}"));
    (r["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{r}")).to_string(), r["result"]["isError"].as_bool().unwrap())
}
fn read(port: u16, code: &str) -> String { call(port, "run_cliff", json!({"code": code})).0 }
fn wait<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let t = Instant::now();
    loop { if let Some(v) = f() { return v; } assert!(t.elapsed() < Duration::from_secs(60), "timed out waiting for {what}"); std::thread::sleep(Duration::from_millis(100)); }
}
fn with_parts(tag: &str) -> (Run, u16) {
    let (run, port) = seat(tag);
    let (t, e) = call(port, "entity_create", json!({"spec": "IdeModule:chat", "props": {"kind": "pack", "path": "membrane/packs/chat.c1f"}}));
    assert!(!e, "{t}");
    (run, port)
}

#[test]
fn the_four_tools_are_in_the_list() {
    let (_run, port) = seat("bc-list");
    let body = http(port, &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}).to_string());
    for t in ["teleport", "set_state", "chat_read", "chat_post"] { assert!(body.contains(&format!("\"name\":\"{t}\"")), "{t} is listed: {body}"); }
}

#[test]
fn teleport_writes_the_target_and_refuses_a_part_that_does_not_exist() {
    let (_run, port) = with_parts("bc-tp");
    let (t, e) = call(port, "teleport", json!({"part": "chat"}));
    assert!(!e, "{t}");
    assert_eq!(wait("the target", || { let v = read(port, "${'IdeFocus:main'}['target']"); if v == "chat" { Some(v) } else { None } }), "chat");
    let (t, e) = call(port, "teleport", json!({"part": "nothing-here"}));
    assert!(e && t.starts_with("refused"), "{t}");
    let (t, e) = call(port, "teleport", json!({}));
    assert!(e && t.contains("part"), "{t}");
    assert_eq!(read(port, "${'IdeFocus:main'}['target']"), "chat", "a refused call wrote nothing");
}

#[test]
fn set_state_writes_status_and_progress_and_refuses_what_it_does_not_know() {
    let (_run, port) = with_parts("bc-st");
    let (t, e) = call(port, "set_state", json!({"part": "chat", "state": "under construction", "progress": 0.4}));
    assert!(!e, "{t}");
    wait("the status", || { if read(port, "${'IdeModule:chat'}['status']") == "under construction" { Some(()) } else { None } });
    assert_eq!(read(port, "${'IdeModule:chat'}['progress']"), "0.4");
    let (t, e) = call(port, "set_state", json!({"part": "chat", "state": "parked"}));
    assert!(!e, "{t}");
    wait("parked", || { if read(port, "${'IdeModule:chat'}['status']") == "parked" { Some(()) } else { None } });
    assert_eq!(read(port, "${'IdeModule:chat'}['progress']"), "0.4", "no progress given: unchanged");
    let (t, e) = call(port, "set_state", json!({"part": "chat", "state": "dancing"}));
    assert!(e && t.starts_with("refused") && t.contains("stable"), "{t}");
    let (t, e) = call(port, "set_state", json!({"part": "chat", "state": "stable", "progress": 1.5}));
    assert!(e && t.starts_with("refused"), "{t}");
    let (t, e) = call(port, "set_state", json!({"part": "nope", "state": "stable"}));
    assert!(e && t.starts_with("refused"), "{t}");
    assert_eq!(read(port, "${'IdeModule:chat'}['status']"), "parked", "refused calls wrote nothing");
}

#[test]
fn chat_post_puts_an_agent_message_in_the_components_chat_and_chat_read_lists_it_in_order() {
    let (_run, port) = with_parts("bc-chat");
    let (t, e) = call(port, "chat_read", json!({"component": "chat"}));
    assert!(!e && t.contains("no messages"), "{t}");
    let (t, e) = call(port, "chat_post", json!({"component": "chat", "text": "first from the agent"}));
    assert!(!e, "{t}");
    std::thread::sleep(Duration::from_millis(30));
    let (t, e) = call(port, "chat_post", json!({"component": "chat", "text": "second from the agent"}));
    assert!(!e, "{t}");
    let t = wait("both messages", || { let (t, _) = call(port, "chat_read", json!({"component": "chat"})); if t.contains("second") { Some(t) } else { None } });
    let (a, b) = (t.find("first from the agent").unwrap(), t.find("second from the agent").unwrap());
    assert!(a < b && t.contains("agent: first from the agent"), "oldest first: {t}");
    // it is the component's chat only, and not an answer
    assert_eq!(read(port, "[m.eid for m in instances('ChatMessage') if startswith(m.eid, 'membrane::Chat:main:message:')]"), "[]", "the project chat holds none");
    assert!(read(port, "${'ChatMark:ide-chat'}['reply_at']").starts_with("null"), "a post does not answer anything");
    let (t, e) = call(port, "chat_post", json!({"component": "nope", "text": "x"}));
    assert!(e && t.starts_with("refused"), "{t}");
    let (t, e) = call(port, "chat_post", json!({"component": "chat", "text": "  "}));
    assert!(e && t.starts_with("refused"), "{t}");
}

#[test]
fn working_on_writes_the_five_ws_and_done_clears_them_and_an_empty_one_is_refused() {
    let (_run, port) = with_parts("bc-act");
    let (t, e) = call(port, "working_on", json!({"part": "chat", "who": "fork-7", "what": "per-chat stamps", "why": "he asked"}));
    assert!(!e, "{t}");
    let a = wait("the activity", || { let v = read(port, "${'IdeModule:chat'}['activity']"); if v.contains("fork-7") { Some(v) } else { None } });
    for w in ["who", "what", "when", "why", "where"] { assert!(a.contains(&format!("'{w}'")) || a.contains(&format!("\"{w}\"")), "the five W's: {w} in {a}"); }
    assert!(a.contains("per-chat stamps") && a.contains("he asked") && a.contains("chat"), "{a}");
    assert_eq!(read(port, "type(${${'IdeModule:chat'}['activity']}['when'])").contains("null"), false, "when is stamped");
    for missing in ["who", "what", "why"] {
        let mut args = json!({"part": "chat", "who": "w", "what": "x", "why": "y"});
        args[missing] = json!("  ");
        let (t, e) = call(port, "working_on", args);
        assert!(e && t.starts_with("refused") && t.contains(missing), "{missing}: {t}");
    }
    let (t, e) = call(port, "working_on", json!({"part": "chat", "done": true}));
    assert!(!e, "{t}");
    wait("cleared", || { if read(port, "${'IdeModule:chat'}['activity']").starts_with("null") { Some(()) } else { None } });
}

#[test]
fn needs_you_lists_the_agents_unanswered_component_messages_in_the_five_ws() {
    let (_run, port) = with_parts("bc-needs");
    let (t, _) = call(port, "needs_you", json!({}));
    assert!(t.contains("nothing"), "{t}");
    let (t, e) = call(port, "chat_post", json!({"component": "chat", "text": "can I drop the old stamp?\nit blocks the rename"}));
    assert!(!e, "{t}");
    let t = wait("the entry", || { let (t, _) = call(port, "needs_you", json!({})); if t.contains("where=chat") { Some(t) } else { None } });
    assert!(t.contains("who=agent") && t.contains("what=can I drop the old stamp?") && !t.contains("it blocks the rename") && t.contains("when=") && t.contains("why="), "{t}");
    // he answers in that chat: it no longer waits
    let r = read(port, "('membrane::Chat:session:ide-chat:message:his-1') = ChatMessage(text: 'yes drop it', at: clock + 5, sent_by: 'person')");
    assert!(!r.starts_with("Error"), "{r}");
    wait("answered", || { let (t, _) = call(port, "needs_you", json!({})); if t.contains("nothing") { Some(()) } else { None } });
}

#[test]
fn plan_done_marks_a_plan_done_and_stamps_when_and_refuses_an_unknown_or_finished_plan() {
    let (_run, port) = seat("bc-plan");
    let (t, e) = call(port, "entity_create", json!({"spec": "IdePlan:zeta", "props": {"kind": "pack", "description": "d", "location": "chat", "created": 1}}));
    assert!(!e, "{t}");
    let (t, e) = call(port, "plan_done", json!({"plan": "nothing"}));
    assert!(e && t.starts_with("refused") && t.contains("nothing"), "{t}");
    let (t, e) = call(port, "plan_done", json!({}));
    assert!(e && t.contains("plan"), "{t}");
    let (t, e) = call(port, "plan_done", json!({"plan": "zeta"}));
    assert!(!e, "{t}");
    wait("done", || { if read(port, "${'IdePlan:zeta'}['done']").to_lowercase() == "true" { Some(()) } else { None } });
    let at = read(port, "${'IdePlan:zeta'}['done_at']");
    assert!(at.parse::<f64>().unwrap() > 1.0e9, "done_at is the clock: {at}");
    let (t, e) = call(port, "plan_done", json!({"plan": "zeta"}));
    assert!(e && t.starts_with("refused") && t.contains("already"), "{t}");
    assert_eq!(read(port, "${'IdePlan:zeta'}['done_at']"), at, "a refused call changed nothing");
}

#[test]
fn presence_says_whether_he_is_here_and_since_when_and_his_last_input_when_away() {
    let (_run, port) = seat("bc-pres");
    let (t, e) = call(port, "presence", json!({}));
    assert!(!e && t.contains("unknown"), "{t}");
    let (t, e) = call(port, "entity_update", json!({"spec": "IdePresence:main", "props": {"here": true, "since": 100.5}}));
    assert!(!e, "{t}");
    let t = wait("here", || { let (t, _) = call(port, "presence", json!({})); if t.contains("here=true") { Some(t) } else { None } });
    assert!(t.contains("since=100.5") && !t.contains("away_since"), "{t}");
    let (t, e) = call(port, "entity_update", json!({"spec": "IdePresence:main", "props": {"here": false, "since": 200.5, "last_input_at": 190.25}}));
    assert!(!e, "{t}");
    let t = wait("away", || { let (t, _) = call(port, "presence", json!({})); if t.contains("here=false") { Some(t) } else { None } });
    assert!(t.contains("since=200.5") && t.contains("away_since=190.25"), "{t}");
}

#[test]
fn news_appends_stamped_lines_and_refuses_an_empty_one_and_teleport_takes_a_group() {
    let (_run, port) = with_parts("bc-news");
    let (t, e) = call(port, "news", json!({"part": "chat", "what": "component chats are separate"}));
    assert!(!e, "{t}");
    std::thread::sleep(Duration::from_millis(30));
    let (t, e) = call(port, "news", json!({"part": "chat", "what": "a reply answers only its own chat"}));
    assert!(!e, "{t}");
    let n = wait("two lines", || { let v = read(port, "${'IdeModule:chat'}['news']"); if v.contains("only its own chat") { Some(v) } else { None } });
    assert!(n.contains("component chats are separate") && n.find("separate").unwrap() < n.find("only its own").unwrap(), "oldest first: {n}");
    assert!(n.contains("when"), "each line is stamped: {n}");
    for args in [json!({"part": "chat", "what": "  "}), json!({"part": "chat"}), json!({"part": "nothing", "what": "x"})] {
        let (t, e) = call(port, "news", args);
        assert!(e && t.starts_with("refused"), "{t}");
    }
    let (t, e) = call(port, "teleport", json!({"part": "group:what's new"}));
    assert!(!e, "a group is taken as written (the page decides): {t}");
    wait("the group target", || { if read(port, "${'IdeFocus:main'}['target']") == "group:what's new" { Some(()) } else { None } });
}

#[test]
fn the_boards_rows_carry_no_null_with_a_reason_over_the_door_the_page_reads_plain_nulls() {
    // the live bug: a part with no activity travelled as {"$null": "absent: ..."} (truthy in the page) and every tile was lit
    let (_run, port) = with_parts("bc-rows");
    let (t, e) = call(port, "run_cliff", json!({"code": "${'IdeBoard:main'}['data']"}));
    assert!(!e, "{t}");
    assert!(t.contains("\"id\":\"chat\"") || t.contains("chat"), "the part is a row: {t}");
    assert!(!t.contains("$null"), "an absent value reached the page as a null with a reason: {t}");
}

#[test]
fn a_product_has_the_parts_that_name_it_as_members_and_the_board_groups_by_product() {
    let (_run, port) = with_parts("bc-product");
    for (spec, props) in [("IdeModule:babyseat", json!({"kind": "product"})), ("IdeModule:p1", json!({"kind": "pack", "product": "babyseat"})), ("IdeModule:p2", json!({"kind": "pack", "product": "babyseat"}))] {
        let (t, e) = call(port, "entity_create", json!({"spec": spec, "props": props})); assert!(!e, "{t}");
    }
    let rd = |code: &str| { let (t, e) = call(port, "run_cliff", json!({"code": code})); assert!(!e, "{t}"); t };
    assert_eq!(rd("${'IdeModule:babyseat'}['members']").replace(' ', ""), "[\"p1\",\"p2\"]");
    assert_eq!(rd("${'IdeModule:p1'}['members']"), "[]", "a part has no members");
    let rows = |f: &str| rd(&format!("[{f} for r in ${{'IdeBoard:main'}}['rows'] if r['id'] == 'babyseat']"));
    assert_eq!(rows("r['members']").replace(' ', ""), "[[\"p1\",\"p2\"]]");
    assert_eq!(rows("[c['n'] for c in r['classes']]").replace(' ', ""), "[[\"p1\",\"p2\"]]", "a product previews its members");
    assert_eq!(rows("[c['k'] for c in r['classes']]").replace(' ', ""), "[[\"pack\",\"pack\"]]");
    assert_eq!(rd("[r['product'] for r in ${'IdeBoard:main'}['rows'] if r['id'] == 'p1']").replace(' ', ""), "[\"babyseat\"]");
    assert_eq!(rd("[r['product'] for r in ${'IdeBoard:main'}['rows'] if r['id'] == 'babyseat']"), "[null]", "no product is a plain null");
    let g = rd("${'IdeBoard:main'}['structures']['project']['groups'][-1]"); assert!(g.contains("\"product\"") && g.contains("\"pt\"") && g.contains("true"), "{g}");
    let all = rd("${'IdeBoard:main'}['data']"); assert!(!all.contains("$null"), "{all}");
}

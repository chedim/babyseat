//! THE CHAT WINDOW SHOWS EVERY MESSAGE (operator, 12-28: "it disappeared from the chat, so it is deleted"): a follow-up no longer pushes the person's earlier message out (the last two runs), and a restart no
//! longer hides the messages from before it (`at >= Boot.started`). The page's list is the whole thread, newest first, by message id.
mod common;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn host() -> Host {
    let store = std::env::temp_dir().join(format!("chat-window-{}-{}.sqlite3", std::process::id(), common::unique()));
    let mut o = Options::new(Some(store.to_string_lossy().to_string()));
    o.effects = true;
    let h = Host::open(o).unwrap();
    let r = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap();
    for (i, n) in common::seat_packs(&r, &[], &[]).iter().enumerate() { h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), i == 0).unwrap(); }
    h.rebuild();
    cliffvm::host::boot_started(&h, &props(json!({})), true);
    h.pump();
    h.born("membrane::Chat:main", "Chat", props(json!({"name": "main"})), "person");
    h.pump();
    h
}
fn msg(h: &Host, id: &str, text: &str, at: f64, by: &str) {
    h.born(&format!("membrane::Chat:main:message:{id}"), "ChatMessage", props(json!({"text": text, "at": at, "sent_by": by, "via": "web"})), "person");
    h.pump();
}

#[test]
fn a_follow_up_does_not_push_the_earlier_message_out_and_a_restart_does_not_hide_it() {
    let h = host();
    let t = h.get("Boot:seat", "started").as_f64().unwrap_or(0.0);
    // a boop from before this start, its reply, and a follow-up after the start: three runs
    msg(&h, &format!("{:013}-00000001", ((t - 100.0) * 1000.0) as i64), "boop", t - 100.0, "");
    msg(&h, &format!("{:013}-r", ((t - 99.0) * 1000.0) as i64), "hello", t - 99.0, "reactor");
    msg(&h, &format!("{:013}-00000002", ((t + 1.0) * 1000.0) as i64), "boop again", t + 1.0, "");
    h.born("membrane::ChatView:main", "ChatView", props(json!({"n": 20})), "person");
    h.pump();
    let w = h.get("membrane::ChatView:main", "window");
    assert_eq!(w.as_array().map(|a| a.len()), Some(3), "all three are in the window: {w}");
}

//! The structure part of the banner (operator 2026-11-28: push what is on the graph instead of making the model go looking): `Banner:structure` is a banner part (the
//! multi-banner mechanism, like `Banner:recall`) whose `words` say what the seat has right now: the pages and peers connected (name, kind, state, hidden), the goals (id, status)
//! and the Help topics (names). Every test runs on the SHIPPED packs of the barest seat.
use cliffvm::host::{self, Host, Options};
use serde_json::{json, Map, Value as J};
use std::path::PathBuf;

fn repo() -> PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn seat() -> Host {
    cliffvm::expr::set_eval_time_ms(Some(10_000));
    let mut o = Options::new(None);
    o.effects = false;
    let h = Host::open(o).unwrap();
    let r = repo();
    let list = std::fs::read_to_string(r.join("membrane/apps/barest.packs")).unwrap();
    for (i, n) in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).enumerate() {
        h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), i == 0).unwrap_or_else(|e| panic!("{n}: {e}"));
    }
    let l = h.load_app(&r.join("membrane/apps/barest.c1f"), false).unwrap();
    assert!(l.msgs.is_empty(), "the app loads clean: {:?}", l.msgs);
    h.rebuild();
    host::boot_started(&h, &props(json!({"chat_claude_bin": "/usr/bin/true", "seat_default": "claude", "chat_auth": "login"})), true);
    h.pump();
    h
}
const S: &str = "membrane::Banner:structure";
fn words(h: &Host) -> String { h.get(S, "words").as_str().unwrap_or("").to_string() }

#[test]
fn the_part_is_born_with_the_seat_and_names_the_help_topics() {
    let h = seat();
    let w = words(&h);
    assert!(w.contains("Help topics") && w.contains("start") && w.contains("page"), "the Help topics are named: {w}");
}

#[test]
fn a_connected_page_is_listed_with_its_name_state_and_whether_it_is_hidden() {
    let h = seat();
    h.born("Vm:pabc12345", "Vm", props(json!({"connected_at": 1.0, "talk": "up", "page_hidden": true})), "person"); h.pump();
    let w = words(&h);
    assert!(w.contains("pabc12345") && w.contains("page") && w.contains("connected") && w.contains("hidden"), "{w}");
    h.write("Vm:pabc12345", "page_hidden", json!(false), "person"); h.pump();
    assert!(!words(&h).contains("hidden"), "a page in front is not marked hidden: {}", words(&h));
}

#[test]
fn the_goals_are_listed_with_their_status() {
    let h = seat();
    h.born("Goal:demo", "Goal", props(json!({"status": "open"})), "person"); h.pump();
    let w = words(&h);
    assert!(w.contains("Goal:demo") && w.contains("open"), "{w}");
}

#[test]
fn a_turn_shows_the_part_after_the_main_banner() {
    let h = seat();
    h.born("Vm:pxyz00001", "Vm", props(json!({"connected_at": 1.0, "talk": "up", "page_hidden": false})), "person"); h.pump();
    let t = h.get("membrane::Banner:structure", "text").as_str().unwrap_or("").to_string();
    assert!(t.contains("pxyz00001"), "the part's text is its words: {t}");
}

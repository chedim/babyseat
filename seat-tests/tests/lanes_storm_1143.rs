//! A Reactor round step must not recompute the big getters over the whole chat store (#1143, Memo's seat 2026-12-26: the door stalled for 0.5-1.3 s every few seconds).
mod common;

use cliffvm::host::{self, Host, Options};
use serde_json::{json, Map, Value as J};
use std::path::PathBuf;

fn repo() -> PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }

fn seat() -> (Host, std::sync::Arc<std::sync::atomic::AtomicU64>) {
    cliffvm::expr::set_eval_time_ms(Some(10_000));
    let now = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(1000));
    let n2 = now.clone();
    let mut o = Options::new(None);
    o.effects = false;
    o.clock = Box::new(move || n2.load(std::sync::atomic::Ordering::SeqCst) as f64);
    let h = Host::open(o).unwrap();
    let r = repo();
    for (i, n) in common::seat_packs(&r, &[], &[]).iter().enumerate() {
        h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), i == 0).unwrap_or_else(|e| panic!("{n}: {e}"));
    }
    let l = h.load_app(&r.join("membrane/apps/barest.c1f"), false).unwrap();
    assert!(l.msgs.is_empty(), "the app loads clean: {:?}", l.msgs);
    h.rebuild();
    host::boot_started(&h, &props(json!({"chat_claude_bin": "/usr/bin/true", "seat_default": "claude", "chat_auth": "login"})), true);
    h.pump();
    (h, now)
}
fn calls(h: &Host, prop: &str) -> u64 {
    h.get("Stats:eval", "top_total").as_array().unwrap().iter().filter(|r| r["prop"] == json!(prop)).map(|r| r["calls"].as_u64().unwrap()).sum()
}

const MAKER: &str = "PACK lanesmaker 1\nIMPORT chat 1\nBox.go on-setter make:\n  ALWAYS:\n    membrane::Chat:main:message[this.k] = ChatMessage(text: this.t, at: this.at)\n";

/// the evaluations of `Vm.lanes` while `steps` messages are posted into a store of `chats` messages and 3 Vm roots (each reactor round posts its reply as a Chat message)
fn run(chats: usize, steps: usize) -> u64 {
    let (h, now) = seat();
    h.load_pack("lanesmaker", MAKER).unwrap();
    h.rebuild();
    for p in ["a", "b", "c"] { h.born(&format!("Vm:{p}"), "Vm", props(json!({"kind": "peer", "link": "up"})), "person"); }
    for i in 0..chats {
        h.born(&format!("Box:old{i}"), "Box", props(json!({"k": format!("o{i}"), "t": "hello", "at": i as f64})), "person");
        h.write(&format!("Box:old{i}"), "go", json!(true), "person");
    }
    h.pump();
    h.enable_stats(10.0);
    h.write("Stats:eval", "reset", json!(true), "person");
    now.store(1001, std::sync::atomic::Ordering::SeqCst);
    h.tick();
    for s in 0..steps {
        h.born(&format!("Box:r{s}"), "Box", props(json!({"k": format!("r{s}"), "t": "reply", "at": 1e6 + s as f64})), "person"); h.pump();
        h.write(&format!("Box:r{s}"), "go", json!(true), "person"); h.pump();
    }
    now.store(1100, std::sync::atomic::Ordering::SeqCst);
    h.tick();
    calls(&h, "lanes")
}

#[test]
fn a_message_posted_to_a_chat_does_not_recompute_the_lanes_of_the_mind() {
    let (few, many) = (run(30, 8), run(300, 8));
    assert!(many <= few, "Vm.lanes ran {many} times for 8 posts into 300 chat messages and {few} into 30");
    assert_eq!(many, 0, "Vm.lanes reads the lanes the goal pump keeps, not the whole Chat class: a post is no lane");
}

#[test]
fn a_lane_that_is_posted_still_reaches_the_mind_and_a_cleared_one_leaves() {
    let (h, _now) = seat();
    // the seat's goal graph (the engine's built-in one has no lanes): written as the door's `Pack:goalgraph` does, which replaces the built-in
    h.load_pack("goalgraph", &std::fs::read_to_string(repo().join("membrane/packs/goalgraph.c1f")).unwrap()).unwrap();
    h.rebuild();
    h.born("Vm:a", "Vm", props(json!({"kind": "peer", "link": "up"})), "person");
    h.born("Pool:workers", "Pool", props(json!({"size": 3, "model": "opus"})), "person");
    h.born("Goal:g", "Goal", props(json!({"status": "open", "text": "ship it"})), "person");
    h.pump();
    h.write("Goal:g", "replan", json!("first look"), "person"); h.pump();
    h.write("Pool:workers", "pump", json!(1), "person"); h.pump();
    let l = h.get("Vm:a", "lanes");
    assert_eq!(l.as_array().map(|a| a.len()), Some(1), "{l}");
    assert!(l[0]["text"].as_str().unwrap().contains("You are the PLANNER"), "{l}");
    let id = h.get("Goal:g", "plan_msg").as_str().unwrap().to_string();
    let chat = h.get("Goal:g", "plan_chat").as_str().unwrap().to_string();
    h.write(&format!("membrane::Chat:{chat}:message:{id}"), "reply", json!("done"), "person"); h.pump();
    h.write("Pool:workers", "pump", json!(2), "person"); h.pump();
    assert_eq!(h.get("Vm:a", "lanes"), json!([]));
}

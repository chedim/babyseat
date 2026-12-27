//! The `Future` entity (#1143, docs/time.md): `Future:<id> {offset, after, do}` is a write held until its time and then run once. The pack (`membrane/packs/time.c1f`) plans the
//! second (anchor + offset) and writes it as `at` of the cron peer's entity `cron::Cron:future:<id>`; the peer fires it, and the pack runs the payload. Every test runs on a FAKE
//! CLOCK (nothing sleeps) and the peer is played by `Peer` below, which does what graphlink-cron does (one timer per entity, fired once at or after its `at`); the real peer is
//! exercised by `cron_peer_1143.rs`, the real clock by the host loop only.
mod common;

use cliffvm::fields::LinkVal;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn pack(n: &str) -> String { std::fs::read_to_string(repo().join(format!("membrane/packs/{n}.c1f"))).unwrap_or_else(|e| panic!("{n}.c1f: {e}")) }
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }

const T0: f64 = 1_800_000_000.0;
struct Clock(Arc<AtomicU64>);
impl Clock {
    fn set(&self, t: f64) { self.0.store(t.to_bits(), Ordering::SeqCst); }
    fn get(&self) -> f64 { f64::from_bits(self.0.load(Ordering::SeqCst)) }
}
fn tmp(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("time-{tag}-{}-{}", std::process::id(), common::unique()));
    std::fs::create_dir_all(d.join(".membrane")).unwrap();
    d.canonicalize().unwrap()
}
/// The cron peer: one timer per `cron::Cron:<name>`, armed by a write of `at`, fired once when the clock reaches it (its `fired` is the clock of that turn).
#[derive(Default)]
struct Peer { at: BTreeMap<String, J>, fired: BTreeMap<String, f64>, rev: f64 }
impl Peer {
    fn show(&mut self, h: &Host, id: &str) {
        self.rev += 1.0;
        let at = self.at.get(id).cloned().unwrap_or(J::Null);
        let mut p = props(json!({"at": at, "armed": at.is_number() && !self.fired.contains_key(id)}));
        if let Some(f) = self.fired.get(id) { p.insert("fired".into(), json!(f)); p.insert("status".into(), json!("ok")); }
        h.feed_val(id, LinkVal::Props(p), self.rev);
    }
    /// the peer takes what was written to it, fires what is due, and the seat settles, until nothing moves
    fn turn(&mut self, h: &Host, now: f64) {
        for _ in 0..6 {
            h.pump();
            for (id, prop, v, _) in h.take_forwarded(&|ns| ns == "cron") {
                assert_eq!(prop, "at", "the seat writes only `at` to the cron peer");
                self.fired.remove(&id);
                self.at.insert(id.clone(), v);
                self.show(h, &id);
            }
            let due: Vec<String> = self.at.iter().filter(|(k, v)| v.as_f64().map_or(false, |a| a <= now) && !self.fired.contains_key(*k)).map(|(k, _)| k.clone()).collect();
            for id in due { self.fired.insert(id.clone(), now); self.show(h, &id); }
        }
        h.pump();
    }
    fn armed(&self, name: &str) -> J { self.at.get(&format!("cron::Cron:future:{name}")).cloned().unwrap_or(J::Null) }
}

fn host_at(d: &std::path::Path, c: &Clock, boot: bool) -> Host {
    let cc = c.0.clone();
    let mut o = Options::new(Some(d.join(".membrane/field.sqlite3").to_string_lossy().to_string()));
    o.clock = Box::new(move || f64::from_bits(cc.load(Ordering::SeqCst)));
    let h = Host::open(o).unwrap();
    for n in ["entity", "boot", "cron", "time"] { h.load_pack(n, &pack(n)).unwrap_or_else(|e| panic!("pack {n}: {e}")); }
    // a pack of another owner: a class `time` does not import, so a payload write to it is refused (rule B)
    h.load_pack("lamp", "PACK lamp 1\nPROP Lamp.power: text\nLamp.label getter: 'lamp ' + str(this.power)\n").unwrap();
    h.write("Pack:boot", "privileged", J::Bool(true), "person");   // the host marks the first app's `boot` pack: the root of trust, which grants `time` at the start
    h.set_linked("cron", true);
    h.load_stored_entities();
    h.rebuild();
    if boot { cliffvm::host::boot_started(&h, &Map::new(), true); }
    h.pump();
    h
}
struct World { _d: std::path::PathBuf, c: Clock, h: Host, p: Peer }
fn start(tag: &str) -> World {
    let d = tmp(tag);
    let c = Clock(Arc::new(AtomicU64::new(0)));
    c.set(T0);
    let h = host_at(&d, &c, true);
    let mut w = World { _d: d, c, h, p: Peer::default() };
    w.go(T0);
    w
}
impl World {
    /// move the clock to `t`, let the peer fire what is due and the seat settle
    fn go(&mut self, t: f64) { self.c.set(t); self.p.turn(&self.h, t); }
    fn put(&mut self, eid: &str, cls: &str, p: J) {
        if !self.h.snapshot().contains_key(eid) { self.h.born(eid, cls, Map::new(), "person"); }
        for (k, v) in p.as_object().unwrap() { self.h.write(eid, k, v.clone(), "person"); }
        let t = self.c.get();
        self.p.turn(&self.h, t);
    }
    /// a Future that writes `ran` into the record `Future:log` when it fires
    fn future(&mut self, id: &str, offset: &str, after: J, what: &str) {
        self.put(&format!("Future:{id}"), "Future", json!({"offset": offset, "after": after, "do": {"entity": "Future:log", "prop": "note", "value": what}}));
    }
    fn g(&self, id: &str, p: &str) -> J { self.h.get(&format!("Future:{id}"), p) }
}

#[test]
fn a_future_is_armed_for_anchor_plus_offset_held_until_then_and_runs_its_write_once() {
    let mut w = start("run");
    w.put("Future:log", "Future", json!({}));
    w.future("a", "4s", json!(T0), "ran a");
    assert_eq!(w.g("a", "at"), json!(T0 + 4.0));
    assert_eq!(w.p.armed("a"), json!(T0 + 4.0), "the pack wrote the second to the peer's entity");
    assert_eq!(w.g("a", "state"), json!("pending"));
    w.go(T0 + 3.0);
    assert_eq!(w.g("a", "state"), json!("pending"));
    assert!(w.g("log", "note").is_null(), "nothing runs before its time");
    w.go(T0 + 4.0);
    assert_eq!(w.g("a", "state"), json!("done"));
    assert_eq!(w.g("log", "note"), json!("ran a"), "the payload write ran");
    w.go(T0 + 60.0);
    assert_eq!(w.g("a", "state"), json!("done"), "it runs once");
    for (off, secs) in [("10m", 600.0), ("1h", 3600.0), ("2d", 172800.0), ("0s", 0.0)] {
        w.future("u", off, json!(T0 + 1000.0), "u");
        assert_eq!(w.g("u", "at"), json!(T0 + 1000.0 + secs), "{off}");
        w.h.write("Future:u", "state", json!("cancelled"), "person");
        w.go(T0 + 60.0);
        w.h.write("Future:u", "retire", json!(true), "person");
    }
}

#[test]
fn a_bad_offset_or_anchor_or_payload_is_refused_with_a_reason_and_never_armed() {
    let mut w = start("bad");
    for (i, (off, after, why)) in [("", json!(T0), "offset needs"), ("4", json!(T0), "offset needs"), ("4x", json!(T0), "offset needs"), ("-4s", json!(T0), "offset needs"), ("1.5s", json!(T0), "offset needs"),
        ("4s", J::Null, "after needs"), ("4s", json!("soon"), "not soon")].iter().enumerate() {
        let id = format!("b{i}");
        w.put(&format!("Future:{id}"), "Future", json!({"offset": off, "after": after, "do": {"entity": "Future:log", "prop": "note", "value": 1}}));
        assert!(w.g(&id, "at").is_null(), "{off:?} {after}: unarmed");
        assert!(w.g(&id, "problem").as_str().map_or(false, |t| t.contains(why)), "{off:?} {after}: {}", w.g(&id, "problem"));
        assert_eq!(w.g(&id, "state"), json!("pending"));
        assert!(w.p.armed(&id).is_null());
    }
    w.put("Future:nodo", "Future", json!({"offset": "4s", "after": T0}));
    assert!(w.g("nodo", "problem").as_str().unwrap().contains("do needs"));
    assert!(w.p.armed("nodo").is_null());
}

#[test]
fn a_future_hangs_on_another_and_has_no_time_while_its_anchor_has_none() {
    let mut w = start("chain");
    w.put("Future:log", "Future", json!({}));
    w.future("b", "10m", json!("Future:a"), "ran b");
    assert!(w.g("b", "at").is_null(), "the anchor does not exist yet");
    assert!(w.g("b", "reason").as_str().unwrap().contains("Future:a"), "{}", w.g("b", "reason"));
    assert!(w.p.armed("b").is_null());
    w.future("a", "4s", json!(T0), "ran a");
    assert_eq!(w.g("b", "at"), json!(T0 + 4.0 + 600.0), "the anchor's fire time is the anchor");
    assert_eq!(w.p.armed("b"), json!(T0 + 604.0));
    w.go(T0 + 4.0);
    assert_eq!(w.g("log", "note"), json!("ran a"));
    assert_eq!(w.g("b", "state"), json!("pending"));
    w.go(T0 + 604.0);
    assert_eq!(w.g("log", "note"), json!("ran b"));
    assert_eq!(w.g("b", "state"), json!("done"));
}

#[test]
fn a_pending_future_follows_its_anchor_and_one_that_has_fired_never_moves() {
    let mut w = start("follow");
    w.put("Future:log", "Future", json!({}));
    w.future("a", "4s", json!(T0), "ran a");
    w.future("b", "10s", json!("Future:a"), "ran b");
    assert_eq!(w.p.armed("b"), json!(T0 + 14.0));
    w.put("Future:a", "Future", json!({"after": T0 + 100.0}));
    assert_eq!(w.g("a", "at"), json!(T0 + 104.0));
    assert_eq!(w.g("b", "at"), json!(T0 + 114.0), "the pending Future follows its anchor");
    assert_eq!(w.p.armed("b"), json!(T0 + 114.0), "and its timer moved");
    w.go(T0 + 104.0);
    assert_eq!(w.g("a", "state"), json!("done"));
    w.put("Future:a", "Future", json!({"after": T0 + 5000.0, "offset": "1h"}));
    assert_eq!(w.g("a", "at"), json!(T0 + 104.0), "a Future that has fired never moves");
    assert_eq!(w.g("b", "at"), json!(T0 + 114.0), "so what hangs on it stays");
    w.go(T0 + 200.0);
    assert_eq!(w.g("b", "state"), json!("done"));
    assert_eq!(w.g("log", "note"), json!("ran b"));
}

#[test]
fn anchors_that_lead_back_to_themselves_are_refused_with_a_reason() {
    let mut w = start("cycle");
    w.put("Future:log", "Future", json!({}));
    w.future("x", "1s", json!("Future:x"), "x");
    assert!(w.g("x", "problem").as_str().unwrap().contains("lead back"), "{}", w.g("x", "problem"));
    w.future("a", "1s", json!("Future:b"), "a");
    w.future("b", "1s", json!("Future:c"), "b");
    w.future("c", "1s", json!(T0), "c");
    assert_eq!(w.g("a", "at"), json!(T0 + 3.0));
    w.put("Future:c", "Future", json!({"after": "Future:a"}));      // the ring a -> b -> c -> a
    for n in ["a", "b", "c", "x"] {
        assert!(w.g(n, "problem").as_str().unwrap().contains("lead back"), "{n}: {}", w.g(n, "problem"));
        assert!(w.g(n, "at").is_null() && w.p.armed(n).is_null(), "{n} is never armed");
    }
    w.go(T0 + 100.0);
    assert!(w.g("log", "note").is_null() && w.g("a", "state") == json!("pending"));
    w.put("Future:c", "Future", json!({"after": T0}));              // the ring is broken: they arm again
    assert_eq!(w.g("a", "at"), json!(T0 + 3.0));
}

#[test]
fn a_payload_may_write_a_class_the_pack_neither_owns_nor_imports() {
    // the pack `time` is privileged (boot.c1f grants it: operator 2026-12-27), so rule B does not bind its payload
    let mut w = start("any");
    w.put("Future:p", "Future", json!({"offset": "1s", "after": T0, "do": {"entity": "Lamp:desk", "prop": "power", "value": "on"}}));
    w.go(T0 + 1.0);
    assert_eq!(w.g("p", "state"), json!("done"), "{}", w.g("p", "reason"));
    assert_eq!(w.h.get("Lamp:desk", "power"), json!("on"), "the write reached a class of another pack");
}

#[test]
fn a_write_that_is_refused_fails_the_future_with_the_reason_and_the_entity_stays() {
    let mut w = start("fail");
    // `Lamp.power` is declared text: a number is refused by the engine whoever writes it
    w.put("Lamp:desk", "Lamp", json!({"power": "off"}));
    w.put("Future:f", "Future", json!({"offset": "1s", "after": T0, "do": {"entity": "Lamp:desk", "prop": "power", "value": 7}}));
    w.go(T0 + 1.0);
    assert_eq!(w.g("f", "state"), json!("failed"));
    let r = w.g("f", "reason");
    assert!(r.as_str().map_or(false, |t| t.contains("power")), "the reason is the engine's refusal, not swallowed: {r}");
    assert!(w.h.snapshot().contains_key("Future:f"), "a failed hypothesis is a record");
    assert_eq!(w.h.get("Lamp:desk", "power"), json!("off"), "nothing was written");
    w.go(T0 + 100.0);
    assert_eq!(w.g("f", "state"), json!("failed"), "it never runs again");
}

#[test]
fn cancelling_keeps_the_entity_disarms_the_timer_and_a_fired_future_cannot_be_cancelled() {
    let mut w = start("cancel");
    w.put("Future:log", "Future", json!({}));
    w.future("a", "4s", json!(T0), "ran a");
    w.future("b", "1s", json!(T0), "ran b");
    w.go(T0 + 1.0);
    w.put("Future:a", "Future", json!({"state": "cancelled"}));
    assert_eq!(w.g("a", "state"), json!("cancelled"));
    assert!(w.p.armed("a").is_null(), "the timer is disarmed");
    assert!(w.g("a", "at").is_null());
    assert!(w.h.snapshot().contains_key("Future:a"), "a cancelled Future stays");
    w.go(T0 + 100.0);
    assert!(w.g("log", "note") != json!("ran a"), "it never ran");
    assert_eq!(w.g("a", "state"), json!("cancelled"));
    w.put("Future:b", "Future", json!({"state": "cancelled"}));
    assert_eq!(w.g("b", "state"), json!("done"), "it had fired: it stays as it ended");
}

#[test]
fn a_run_missed_while_the_seat_was_down_is_skipped_and_the_others_are_armed_again() {
    let d = tmp("restart");
    let c = Clock(Arc::new(AtomicU64::new(0)));
    c.set(T0);
    let mut w = World { _d: d.clone(), h: host_at(&d, &c, true), c: Clock(c.0.clone()), p: Peer::default() };
    w.go(T0);
    w.put("Future:log", "Future", json!({}));
    w.future("soon", "10s", json!(T0), "soon");
    w.future("later", "1h", json!(T0), "later");
    drop(w);
    c.set(T0 + 100.0);                                  // the seat was down for 100 s
    let mut w = World { _d: d.clone(), h: host_at(&d, &c, true), c: Clock(c.0.clone()), p: Peer::default() };
    w.go(T0 + 100.0);
    assert_eq!(w.g("soon", "state"), json!("failed"), "its time passed while the seat was down");
    assert!(w.g("soon", "reason").as_str().unwrap().contains("seat was down"), "{}", w.g("soon", "reason"));
    assert!(w.g("log", "note").is_null(), "no catch-up");
    assert_eq!(w.p.armed("soon"), J::Null);
    assert_eq!(w.g("later", "state"), json!("pending"));
    assert_eq!(w.p.armed("later"), json!(T0 + 3600.0), "the peer forgot its timers: the seat's start arms them again");
    w.go(T0 + 3600.0);
    assert_eq!(w.g("log", "note"), json!("later"));
}

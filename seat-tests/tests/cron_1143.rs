//! The `Cron` entity (#1143, operator 2026-11-16): `Cron:<name> {schedule, enabled}`. The pack (`membrane/packs/cron.c1f`) parses the schedule, computes the
//! next time and writes it as `at` of the cron peer's entity `cron::Cron:<name>` (the peer fires it: `cron_peer_1143.rs` runs the real peer; here no peer is joined, the plan is only computed).
//! Every test runs on a FAKE CLOCK (a settable time handed to the host: nothing sleeps) in a fixed
//! zone with no daylight saving (`TZ=Etc/GMT-2`, UTC+2), so the expected epochs are plain arithmetic.
mod common;

use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn pack(n: &str) -> String { std::fs::read_to_string(repo().join(format!("membrane/packs/{n}.c1f"))).unwrap_or_else(|e| panic!("{n}.c1f: {e}")) }
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }

extern "C" { fn tzset(); }
/// UTC+2 all year (POSIX `Etc/GMT-2`), set before any local-time call of this process
fn zone() { static ONCE: std::sync::Once = std::sync::Once::new(); ONCE.call_once(|| { std::env::set_var("TZ", "Etc/GMT-2"); unsafe { tzset(); } }); }
const TZ_OFF: f64 = 7200.0;
/// the epoch second of a LOCAL wall time (UTC+2): 2026-11-16 is day 20773 since 1970 (a Monday)
fn at(day: i64, h: i64, m: i64) -> f64 { (day * 86400 + h * 3600 + m * 60) as f64 - TZ_OFF }
const MON: i64 = 20773;          // 2026-11-16, a Monday

struct Clock(Arc<AtomicU64>);
impl Clock {
    fn set(&self, t: f64) { self.0.store(t.to_bits(), Ordering::SeqCst); }
    fn get(&self) -> f64 { f64::from_bits(self.0.load(Ordering::SeqCst)) }
    fn add(&self, s: f64) { self.set(self.get() + s); }
}
fn tmp(tag: &str) -> std::path::PathBuf {
    let n = common::unique();
    let d = std::env::temp_dir().join(format!("cron-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(d.join(".membrane")).unwrap();
    d.canonicalize().unwrap()
}
fn store_path(d: &std::path::Path) -> String { d.join(".membrane/field.sqlite3").to_string_lossy().to_string() }
/// a host on `d`'s store with the packs the Cron needs, on the fake clock `c`; `boot` tells it has started (a restart: the timers are re-armed)
fn host_at(d: &std::path::Path, c: &Clock, boot: bool) -> Host {
    zone();
    let cc = c.0.clone();
    let h = Host::open({ let mut o = Options::new(Some(store_path(d))); o.clock = Box::new(move || f64::from_bits(cc.load(Ordering::SeqCst))); o }).unwrap();
    for n in ["entity", "boot", "cron", "cron_probe"] { h.load_pack(n, &pack_or_probe(n)).unwrap_or_else(|e| panic!("pack {n}: {e}")); }
    h.load_stored_entities();
    h.rebuild();
    if boot { cliffvm::host::boot_started(&h, &Map::new(), true); }
    h.pump();
    h
}
/// a test pack of its own: a counter that reacts to `Cron.fired` with an ordinary setter (what a user's pack does)
fn pack_or_probe(n: &str) -> String {
    if n != "cron_probe" { return pack(n); }
    "PACK cron_probe 1\nIMPORT cron 1\nCron.fired on-setter probe-count:\n  ALWAYS:\n    this.seen = (this.seen or 0) + 1\n".to_string()
}
fn put(h: &Host, eid: &str, cls: &str, p: J) {
    // like the door's `entity_write`: the entity is made, then each property is a write (a setter on it fires)
    if !h.snapshot().contains_key(eid) { h.born(eid, cls, Map::new(), "person"); }
    for (k, v) in p.as_object().unwrap() { h.write(eid, k, v.clone(), "person"); }
    h.pump();
}
/// move the fake clock to `t`, let the host fire what is due and settle
fn go(h: &Host, c: &Clock, t: f64) { c.set(t); for _ in 0..4 { h.pump(); } }

fn s(h: &Host, name: &str, p: &str) -> J { h.get(&format!("Cron:{name}"), p) }
const T0: (i64, i64, i64) = (MON, 10, 30);      // Monday 2026-11-16 10:30 local; the tests start 30 s later
fn t0() -> f64 { at(T0.0, T0.1, T0.2) + 30.0 }
fn start(tag: &str) -> (std::path::PathBuf, Clock, Host) {
    let d = tmp(tag);
    let c = Clock(Arc::new(AtomicU64::new(0)));
    c.set(t0());
    let h = host_at(&d, &c, true);
    (d, c, h)
}
/// a Cron with this schedule, born at the start time
fn cron(h: &Host, name: &str, sched: &str) { put(h, &format!("Cron:{name}"), "Cron", json!({"schedule": sched})); }

#[test]
fn a_bad_schedule_is_refused_with_a_reason_and_never_guessed() {
    let (_d, _c, h) = start("bad");
    for (i, (sched, why)) in [
        ("", "needs a schedule"), ("   ", "needs a schedule"), ("* * * *", "5 fields"), ("* * * * * *", "5 fields"), ("61 * * * *", "bad cron field minute: 61"),
        ("*/0 * * * *", "bad cron field minute: */0"), ("5-1 * * * *", "bad cron field minute: 5-1"), ("a * * * *", "bad cron field minute: a"),
        ("* 24 * * *", "bad cron field hour: 24"), ("* * 0 * *", "bad cron field day-of-month: 0"), ("* * * 13 *", "bad cron field month: 13"), ("* * * * 8", "bad cron field day-of-week: 8"),
        ("* * * jan *", "bad cron field month: jan"), ("1,,2 * * * *", "bad cron field minute"), ("1, * * * *", "bad cron field minute"), ("1.5 * * * *", "bad cron field minute: 1.5"),
        ("@daily", "the only @-form"), ("@every", "unknown schedule"), ("@every 0s", "bad @every"), ("@every 5x", "bad @every"), ("@every s", "bad @every"), ("@every 1.5s", "bad @every"),
        ("0 0 31 2 *", "matches no day"),
    ].iter().enumerate() {
        let n = format!("b{i}");
        cron(&h, &n, sched);
        let p = s(&h, &n, "problem");
        assert!(p.as_str().map_or(false, |t| t.contains(why)), "{sched:?}: wanted a problem with {why:?}, got {p}");
        assert!(s(&h, &n, "next").is_null() && s(&h, &n, "fired").is_null(), "{sched:?}: a refused schedule is never armed");
    }
}

#[test]
fn a_good_schedule_has_no_problem() {
    let (_d, _c, h) = start("good");
    for (i, sched) in ["* * * * *", "*/5 * * * *", "0 9 * * 1-5", "5,10,15 */2 1-15 1,6 0", "10-40/10 * * * *", "0 0 29 2 *", "0 8 * * 7", "@every 1s", "@every 30s", "@every 5m", "@every 2h", "@every 1d"].iter().enumerate() {
        let n = format!("g{i}");
        cron(&h, &n, sched);
        assert!(s(&h, &n, "problem").is_null(), "{sched:?}: {}", s(&h, &n, "problem"));
        assert!(s(&h, &n, "next").is_number(), "{sched:?} is armed: {}", s(&h, &n, "next"));
    }
}

#[test]
fn next_is_the_first_matching_minute_strictly_after_now_in_the_local_zone() {
    let (_d, _c, h) = start("next");
    let w = |d: i64, hh: i64, m: i64| at(d, hh, m);
    // (schedule, the expected next): now is Monday 10:30:30 (local, UTC+2)
    for (i, (sched, want)) in [
        ("* * * * *", w(MON, 10, 31)), ("*/15 * * * *", w(MON, 10, 45)), ("31 10 * * *", w(MON, 10, 31)),
        ("30 10 * * *", w(MON + 1, 10, 30)),                       // 10:30 is not after 10:30:30
        ("0 9 * * *", w(MON + 1, 9, 0)), ("0 9 * * 1-5", w(MON + 1, 9, 0)), ("0 9 * * 6", w(MON + 5, 9, 0)),
        ("0 8 * * 7", w(MON + 6, 8, 0)), ("0 8 * * 0", w(MON + 6, 8, 0)),             // Sunday is 0 and 7
        ("0 0 1 * *", w(MON + 15, 0, 0)),                          // 1 December
        ("0 12 31 * *", w(MON + 45, 12, 0)),                       // November has 30 days: 31 December
        ("0 0 13 * 5", w(MON + 4, 0, 0)),                          // the 13th OR a Friday: Friday 20 November comes first
        ("0 0 13 * *", w(MON + 27, 0, 0)),                         // the 13th alone: 13 December
        ("0 0 * * 5", w(MON + 4, 0, 0)),                           // a Friday alone
        ("0 0 29 2 *", w(MON + 470, 0, 0)),                        // 29 February 2028: the far search
        ("10-40/10 11 * * *", w(MON, 11, 10)), ("0 */6 * * *", w(MON, 12, 0)),
        ("0 0 1 1,7 *", w(MON + 46, 0, 0)),                        // 1 January 2027
        ("@every 90s", t0() + 90.0), ("@every 2h", t0() + 7200.0), ("@every 1d", t0() + 86400.0), ("@every 1s", t0() + 1.0),
    ].iter().enumerate() {
        let n = format!("n{i}");
        cron(&h, &n, sched);
        assert!(s(&h, &n, "problem").is_null(), "{sched:?}: {}", s(&h, &n, "problem"));
        assert_eq!(s(&h, &n, "next").as_f64(), Some(*want), "{sched:?}");
    }
}

#[test]
fn disabling_disarms_and_writing_the_schedule_arms_again() {
    let (_d, c, h) = start("rearm");
    cron(&h, "r", "@every 10s");
    put(&h, "Cron:r", "Cron", json!({"enabled": false}));
    assert!(s(&h, "r", "next").is_null(), "a disabled Cron has no next");
    go(&h, &c, t0() + 100.0);
    assert!(s(&h, "r", "fired").is_null() && s(&h, "r", "seen").is_null(), "a disarmed timer never fires");
    put(&h, "Cron:r", "Cron", json!({"enabled": true}));
    assert_eq!(s(&h, "r", "next").as_f64(), Some(t0() + 110.0), "armed again from now");
    // a new schedule replaces the armed timer: the old time must not fire
    put(&h, "Cron:r", "Cron", json!({"schedule": "@every 1h"}));
    assert_eq!(s(&h, "r", "next").as_f64(), Some(t0() + 100.0 + 3600.0));
    go(&h, &c, t0() + 115.0);
    assert!(s(&h, "r", "fired").is_null(), "the replaced timer is gone");
    // a schedule that is refused disarms too
    put(&h, "Cron:r", "Cron", json!({"schedule": "nonsense"}));
    assert!(s(&h, "r", "problem").is_string() && s(&h, "r", "next").is_null());
    go(&h, &c, t0() + 9000.0);
    assert!(s(&h, "r", "fired").is_null());
}


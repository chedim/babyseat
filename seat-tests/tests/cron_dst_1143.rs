//! A `Cron` on a daylight-saving change day (#1143): the pack plans through the builtin `cron_next` (cliffvm 0.8.5), so a wall time the clock skips fires once at the
//! first instant after the gap and a wall time that happens twice fires once, at its first occurrence. `cron_1143.rs` runs in a zone with no change days; this file
//! runs in `Europe/Berlin` (its own process: the zone is set once). A seat with no zone database cannot run it.
mod common;

use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn pack(n: &str) -> String { std::fs::read_to_string(repo().join(format!("membrane/packs/{n}.c1f"))).unwrap_or_else(|e| panic!("{n}.c1f: {e}")) }

extern "C" { fn tzset(); }
fn zone() { static ONCE: std::sync::Once = std::sync::Once::new(); ONCE.call_once(|| { std::env::set_var("TZ", "Europe/Berlin"); unsafe { tzset(); } }); }

/// a host on a fake clock at `t0` with the packs the Cron needs, started
fn host_at(t0: f64) -> Host {
    zone();
    let d = std::env::temp_dir().join(format!("cron-dst-{}-{}", std::process::id(), common::unique()));
    std::fs::create_dir_all(d.join(".membrane")).unwrap();
    let store = d.canonicalize().unwrap().join(".membrane/field.sqlite3").to_string_lossy().to_string();
    let c = Arc::new(AtomicU64::new(t0.to_bits()));
    let h = Host::open({ let mut o = Options::new(Some(store)); o.clock = Box::new(move || f64::from_bits(c.load(Ordering::SeqCst))); o }).unwrap();
    for n in ["entity", "boot", "cron"] { h.load_pack(n, &pack(n)).unwrap_or_else(|e| panic!("pack {n}: {e}")); }
    h.load_stored_entities();
    h.rebuild();
    cliffvm::host::boot_started(&h, &Map::new(), true);
    h.pump();
    h
}
fn next_of(h: &Host, sched: &str) -> J {
    h.born("Cron:x", "Cron", Map::new(), "person");
    h.write("Cron:x", "schedule", json!(sched), "person");
    h.pump();
    h.get("Cron:x", "next")
}

#[test]
fn a_wall_time_the_clock_skips_fires_once_at_the_first_instant_after_the_gap() {
    // 2026-03-29 00:30 local (UTC+1); at 02:00 the clocks go to 03:00 (UTC+2): 02:30 does not exist
    let h = host_at(1774740600.0);                                   // 2026-03-28 23:30 UTC
    assert_eq!(next_of(&h, "30 2 * * *").as_f64(), Some(1774746000.0), "03:00 local = 01:00 UTC");
}

#[test]
fn a_wall_time_that_happens_twice_fires_once_at_its_first_occurrence() {
    // 2026-10-25 00:30 local (UTC+2); at 03:00 the clocks go back to 02:00 (UTC+1): 02:30 happens twice
    let h = host_at(1792881000.0);                                   // 2026-10-24 22:30 UTC
    assert_eq!(next_of(&h, "30 2 * * *").as_f64(), Some(1792888200.0), "the first 02:30 (CEST) = 00:30 UTC");
}

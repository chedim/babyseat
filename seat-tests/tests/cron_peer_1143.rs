//! The seat with the REAL graphlink-cron peer (docs/graph-link.md, section 18d): the `Cron:<name>` pack plans the next second and writes it as `at` of `cron::Cron:<name>`; the peer fires it and the pack turns
//! its `fired` into `Cron:<name>.fired = {id, at}`, which an ordinary setter reacts to. The wall clock is the real one: `@every 1s` is the smallest tick.
#![cfg(all(feature = "bin", unix))]
mod common;

use serde_json::json;

fn tmp(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("cron-peer-{tag}-{}-{}", std::process::id(), common::unique()));
    std::fs::create_dir_all(&d).unwrap();
    d.canonicalize().unwrap()
}
fn num(t: &str) -> f64 { t.trim().trim_matches('"').parse().unwrap_or(-1.0) }

#[test]
fn a_cron_is_planned_by_the_pack_fired_by_the_peer_and_stops_when_disabled() {
    let name = common::peer_name("c");
    let seat = common::start_peer_seat(&tmp("seat"), vec![common::peer_decl("cron", &name, "cron", &[])], &[]);
    seat.peers_up("cron");
    // a pack of the model's own reacts to the event with an ordinary setter
    seat.write("Pack:tickcount", "text", json!("PACK tickcount 1\nIMPORT cron 1\nCron.fired on-setter tickcount-n:\n  ALWAYS:\n    this.seen = (this.seen or 0) + 1\n"));
    seat.write("Cron:tick", "schedule", json!("@every 1s"));
    common::wait_for("the plan is made", common::WAIT, || if num(&seat.read("Cron:tick", "next")) > 1.0e9 { Some(()) } else { None });
    common::wait_for("the first fire", common::WAIT, || if num(&seat.read("Cron:tick", "seen")) >= 1.0 { Some(()) } else { None });
    common::wait_for("the second fire", common::WAIT, || if num(&seat.read("Cron:tick", "seen")) >= 2.0 { Some(()) } else { None });
    let at = num(&seat.cliff("${'Cron:tick'}['fired']['at']"));
    assert!(at > 1.0e9 && num(&seat.read("Cron:tick", "last")) >= at, "the event names the second the schedule named");
    assert!(num(&seat.read("cron::Cron:tick", "at")) > 1.0e9, "the peer's entity holds what is armed");
    // disabled: nothing is planned and nothing fires any more
    seat.write("Cron:tick", "enabled", json!(false));
    common::wait_for("no plan", common::WAIT, || if seat.read("Cron:tick", "next").contains("null") { Some(()) } else { None });
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let n = num(&seat.read("Cron:tick", "seen"));
    std::thread::sleep(std::time::Duration::from_millis(3500));
    assert_eq!(num(&seat.read("Cron:tick", "seen")), n, "a disarmed timer fires no more");
}

//! THE MANUAL SMOKE of the `orbit` pack (`cargo test --release --test orbit_smoke_1143 -- --ignored --nocapture`, with CLIFFVM_DIST holding `bin/cliffvm` and `bin/graphlink-render`): a seat with the pack and the REAL
//! graphlink-render peer shows a scene of boxes in a WINDOW for about 15 seconds. It opens a window on this machine. Nobody can drag a window from a test, so the test cannot make a pointer sample: it checks that the seat
//! READS the peer's `Pointer` over the link (`Orbit.sample`), and then writes the pack's own plans (`Orbit.turn`, `Orbit.zoom`) so the pack's setters write the camera across the real link: the camera moves in the peer
//! and the window turns. The step from a pointer sample to a plan is covered in process (`orbit_1143.rs`).
#![cfg(all(feature = "bin", unix))]
mod common;

use serde_json::json;
use std::time::Duration;

fn num(t: &str) -> f64 { t.trim().trim_matches('"').parse().unwrap_or(f64::NAN) }

#[test]
#[ignore = "opens a real window for about 15 seconds"]
fn the_pack_turns_the_camera_of_a_real_peers_window() {
    let d = std::env::temp_dir().join(format!("orbit-smoke-{}-{}", std::process::id(), common::unique()));
    std::fs::create_dir_all(&d).unwrap();
    let name = common::peer_name("o");
    let seat = common::start_peer_seat(&d, vec![common::peer_decl("render", &name, "render", &[])], &[]);
    seat.peers_up("render");
    let w = |spec: &str, prop: &str, v: serde_json::Value| { let r = seat.write(spec, prop, v); assert!(!r.contains("refused"), "{spec}.{prop}: {r}"); };
    for (k, v) in [("mode", json!("persp")), ("yaw", json!(0.6)), ("pitch", json!(0.5)), ("dist", json!(14.0)), ("fov", json!(0.6)), ("tx", json!(0)), ("ty", json!(0)), ("tz", json!(0)), ("near", json!(0.1)), ("far", json!(200))] { w("render::Camera:c", k, v); }
    w("render::Node:r", "pos", json!([0, 0, 0]));
    for (n, (p, c)) in [([-3, 0, 0], "#3cb4ff"), ([0, 0, 0], "#ffb03c"), ([3, 0, 0], "#7be07b")].iter().enumerate() {
        let id = format!("render::Node:b{n}");
        for (k, v) in [("parent", json!("render::Node:r")), ("kind", json!("box")), ("pos", json!(p)), ("size", json!([2, 2, 2])), ("colour", json!(c))] { w(&id, k, v); }
    }
    for (k, v) in [("width", json!(480)), ("height", json!(320)), ("background", json!("#101820")), ("camera", json!("render::Camera:c")), ("root", json!("render::Node:r")), ("title", json!("orbit smoke")), ("output", json!("window"))] { w("render::Surface:s", k, v); }
    w("Orbit:s", "on", json!(true));
    // a read of a peer's entity from a one-shot clifflet is pending (its subscription is dropped before the answer): a probe pack of the test holds the reads, as a pack of a seat does
    seat.write("Pack:smokeprobe", "text", json!("PACK smokeprobe 1\nProbe.status getter: ${'render::Surface:s'}['status']\nProbe.closed getter: ${'render::Surface:s'}['closed']\nProbe.yaw getter: ${'render::Camera:c'}['yaw']\nProbe.pitch getter: ${'render::Camera:c'}['pitch']\nProbe.dist getter: ${'render::Camera:c'}['dist']\n"));
    seat.write("Probe:p", "on", json!(true));
    let cam = |p: &str| num(&seat.read("Probe:p", p));
    common::wait_for("the window is open", common::WAIT, || if seat.read("Probe:p", "status").contains("ok") && seat.read("Probe:p", "closed").to_lowercase().contains("false") { Some(()) } else { None });
    common::wait_for("the seat reads the peer's Pointer through the link", common::WAIT, || if seat.read("Orbit:s", "sample").contains("seq") { Some(()) } else { None });
    eprintln!("sample over the link: {}", seat.read("Orbit:s", "sample"));
    let (yaw0, pitch0, dist0) = (cam("yaw"), cam("pitch"), cam("dist"));
    // the pack's plans, as a drag and a wheel would make them: a slow orbit for ~12 s, then a zoom in
    for i in 1..=8 {
        w("Orbit:s", "turn", json!({"dx": -40, "dy": 6, "seq": i}));
        std::thread::sleep(Duration::from_millis(1500));
    }
    w("Orbit:s", "zoom", json!({"d": 3, "seq": 99}));
    std::thread::sleep(Duration::from_millis(1500));
    let (yaw1, pitch1, dist1) = (cam("yaw"), cam("pitch"), cam("dist"));
    eprintln!("camera: yaw {yaw0} -> {yaw1}, pitch {pitch0} -> {pitch1}, dist {dist0} -> {dist1}; status {}", seat.read("Probe:p", "status"));
    assert!(yaw1 > yaw0 + 2.0, "8 turns of dx -40 add 8 * 0.32 to the yaw");
    assert!(pitch1 > pitch0 && pitch1 <= 1.45, "pitch");
    assert!(dist1 < dist0 && dist1 >= 0.3 * dist0, "dist");
    assert!(seat.read("Probe:p", "status").contains("ok"));
}

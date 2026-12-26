//! The `orbit` pack (#1143, docs/render-orbit.md): the pointer samples of the render peer (`render::Pointer:<s>`: x, y, down, wheel, seq) turn the camera the surface names (`render::Camera:<c>`).
//! In process, no peer binary: the test writes the samples as the peer would (`seq` rising) and reads the camera back. The numbers are the page's (`ship_canvas.js`).
mod common;

use cliffvm::fields::LinkVal;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};
use std::collections::BTreeMap;

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn pack(n: &str) -> String { std::fs::read_to_string(repo().join(format!("membrane/packs/{n}.c1f"))).unwrap_or_else(|e| panic!("{n}.c1f: {e}")) }
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }

/// The seat, and the peer as the test plays it: the peer owns `render::` (a link is up to it), the seat reads its entities as replicas the owner feeds, and what the pack writes there is KEPT for the link
/// (`take_forwarded`); the test, as the owner, applies each write to its own entity and feeds the new value back.
struct Rig { h: Host, seq: u64, rev: f64, owner: BTreeMap<String, Map<String, J>>, writes: Vec<(String, String, J)> }
/// a seat with the pack, the peer's surface `s` with its camera `c` (yaw 0.5, pitch 0.5, dist 10), and an `Orbit:s` unless `orbit` is false
fn rig(orbit: bool) -> Rig { rig_with(orbit, true) }
/// `camera_first` false: the peer's camera and surface are shown only after the Orbit exists (a replica read that is pending when the pack first asks)
fn rig_with(orbit: bool, camera_first: bool) -> Rig {
    let mut o = Options::new(None); o.effects = false;
    let h = Host::open(o).unwrap();
    for n in ["entity", "boot", "orbit"] { h.load_pack(n, &pack(n)).unwrap_or_else(|e| panic!("pack {n}: {e}")); }
    h.set_linked("render", true);
    h.pump();
    let mut r = Rig { h, seq: 0, rev: 0.0, owner: BTreeMap::new(), writes: vec![] };
    if camera_first { r.show_camera(); }
    if orbit { r.h.born("Orbit:s", "Orbit", props(json!({"on": true})), "person"); r.h.pump(); }
    r
}
impl Rig {
    fn show_camera(&mut self) {
        self.own("render::Camera:c", json!({"yaw": 0.5, "pitch": 0.5, "dist": 10.0}));
        self.own("render::Surface:s", json!({"camera": "render::Camera:c"}));
    }
    /// the owner shows an entity with these props (all of them, at once, as one `val`)
    fn own(&mut self, eid: &str, p: J) {
        self.rev += 1.0;
        self.owner.insert(eid.to_string(), props(p.clone()));
        self.h.feed_val(eid, LinkVal::Props(props(p)), self.rev);
        self.h.pump();
    }
    /// the owner takes what the pack wrote, applies it and shows the result, until nothing more is written
    fn settle(&mut self) {
        for _ in 0..8 {
            let out = self.h.take_forwarded(&|ns| ns == "render");
            if out.is_empty() { return; }
            for (id, prop, val, _) in out {
                self.writes.push((id.clone(), prop.clone(), val.clone()));
                let mut e = self.owner.get(&id).cloned().unwrap_or_default();
                e.insert(prop, val);
                self.own(&id, J::Object(e));
            }
        }
    }
    /// the peer reports a pointer: the whole sample at once, `seq` one more
    fn sample(&mut self, x: Option<f64>, y: Option<f64>, down: bool, wheel: f64) {
        self.seq += 1;
        self.own("render::Pointer:s", json!({"x": x, "y": y, "down": down, "wheel": wheel, "seq": self.seq}));
        for _ in 0..4 { self.h.pump(); }
        self.settle();
    }
    fn cam(&self, p: &str) -> f64 { self.owner["render::Camera:c"][p].as_f64().unwrap() }
    fn at(&mut self, x: f64, y: f64, down: bool) { self.sample(Some(x), Some(y), down, 0.0); }
}
fn close(a: f64, b: f64) -> bool { (a - b).abs() < 1e-3 }

#[test]
fn a_left_drag_turns_yaw_and_pitch_by_the_pages_numbers() {
    let mut r = rig(true);
    r.at(100.0, 100.0, false);
    r.at(100.0, 100.0, true);                 // the press
    assert!(close(r.cam("yaw"), 0.5) && close(r.cam("pitch"), 0.5), "a press alone turns nothing");
    r.at(110.0, 100.0, true);                 // 10 px right: past the 4 px rule, the whole movement from the press counts
    assert!(close(r.cam("yaw"), 0.5 - 10.0 * 0.008), "yaw {}", r.cam("yaw"));
    assert!(close(r.cam("pitch"), 0.5));
    r.at(110.0, 120.0, true);                 // 20 px down
    assert!(close(r.cam("pitch"), 0.5 + 20.0 * 0.006), "pitch {}", r.cam("pitch"));
    assert!(close(r.cam("yaw"), 0.5 - 10.0 * 0.008), "yaw is where it was");
    assert!(close(r.cam("dist"), 10.0), "no wheel, no zoom");
}

#[test]
fn a_press_that_stays_within_four_pixels_is_a_click_and_turns_nothing() {
    let mut r = rig(true);
    r.at(100.0, 100.0, true);
    r.at(102.0, 103.0, true);                 // 3.6 px away
    assert!(close(r.cam("yaw"), 0.5) && close(r.cam("pitch"), 0.5), "within 4 px: a click, not a turn");
    r.at(100.0, 100.0, true);
    assert!(close(r.cam("yaw"), 0.5) && close(r.cam("pitch"), 0.5));
    r.at(100.0, 100.0, false);                // released
    assert!(close(r.cam("yaw"), 0.5) && close(r.cam("pitch"), 0.5));
    r.at(100.0, 100.0, true);                 // a new press, then 5 px: now it turns, by the whole 5 px from the press point
    r.at(105.0, 100.0, true);
    assert!(close(r.cam("yaw"), 0.5 - 5.0 * 0.008), "yaw {}", r.cam("yaw"));
}

#[test]
fn moving_without_the_button_and_a_sample_outside_the_window_turn_nothing() {
    let mut r = rig(true);
    r.at(10.0, 10.0, false);
    r.at(200.0, 150.0, false);
    assert!(close(r.cam("yaw"), 0.5) && close(r.cam("pitch"), 0.5), "no button, no drag");
    r.at(100.0, 100.0, true);
    r.sample(None, None, true, 0.0);          // the pointer left the window with the button held: ignored, and the drag is over
    r.at(160.0, 100.0, true);                 // back inside, still held: this is a new press, not a movement of the old one
    assert!(close(r.cam("yaw"), 0.5), "yaw {}", r.cam("yaw"));
    r.at(170.0, 100.0, true);
    assert!(close(r.cam("yaw"), 0.5 - 10.0 * 0.008), "the new press turns: {}", r.cam("yaw"));
}

#[test]
fn pitch_stays_inside_the_pages_limits() {
    let mut r = rig(true);
    r.at(100.0, 100.0, true);
    r.at(100.0, 400.0, true);                 // 300 px down: 0.5 + 1.8 is past the top
    assert!(close(r.cam("pitch"), 1.45), "pitch {}", r.cam("pitch"));
    r.at(100.0, 0.0, true);                   // 400 px up
    assert!(close(r.cam("pitch"), 0.08), "pitch {}", r.cam("pitch"));
}

#[test]
fn the_wheel_difference_zooms_and_the_distance_stays_in_the_range_of_the_home() {
    let mut r = rig(true);
    r.sample(Some(50.0), Some(50.0), false, 0.0);
    r.sample(Some(50.0), Some(50.0), false, 0.0);
    assert!(close(r.cam("dist"), 10.0), "no difference, no zoom");
    r.sample(Some(50.0), Some(50.0), false, 3.0);   // 3 notches up: zoom in by exp(-3 * 100 * 0.001)
    assert!(close(r.cam("dist"), 10.0 * (-0.3f64).exp()), "dist {}", r.cam("dist"));
    r.sample(Some(50.0), Some(50.0), false, 3.0);
    assert!(close(r.cam("dist"), 10.0 * (-0.3f64).exp()), "the same total is no zoom");
    r.sample(Some(50.0), Some(50.0), false, 103.0);
    assert!(close(r.cam("dist"), 3.0), "not nearer than 0.3 of the home: {}", r.cam("dist"));
    r.sample(Some(50.0), Some(50.0), false, -197.0);
    assert!(close(r.cam("dist"), 30.0), "not farther than 3 times the home: {}", r.cam("dist"));
    r.sample(None, None, false, -297.0);            // outside the window: the wheel is not for the surface
    assert!(close(r.cam("dist"), 30.0));
    r.sample(Some(50.0), Some(50.0), false, -297.0);
    assert!(close(r.cam("dist"), 30.0), "and it is not counted later either");
}

#[test]
fn a_peer_that_started_again_is_a_first_sample_not_a_jump() {
    let mut r = rig(true);
    r.sample(Some(50.0), Some(50.0), false, 40.0);
    r.sample(Some(50.0), Some(50.0), false, 41.0);
    let d = r.cam("dist");
    r.seq = 0;                                       // the peer's counter starts over, its wheel total with it
    r.sample(Some(50.0), Some(50.0), false, 0.0);
    assert!(close(r.cam("dist"), d), "dist {} is {}", r.cam("dist"), d);
}

#[test]
fn without_an_orbit_the_camera_is_left_alone() {
    let mut r = rig(false);
    r.at(100.0, 100.0, true);
    r.at(150.0, 160.0, true);
    r.sample(Some(150.0), Some(160.0), true, 5.0);
    assert!(r.writes.is_empty(), "nothing was written to the peer: {:?}", r.writes);
}

#[test]
fn the_same_samples_give_the_same_camera() {
    let run = || {
        let mut r = rig(true);
        r.at(10.0, 10.0, true);
        for i in 1..=12 { r.sample(Some(10.0 + 7.0 * i as f64), Some(10.0 + 3.0 * i as f64), true, i as f64 * 0.5); }
        (r.cam("yaw"), r.cam("pitch"), r.cam("dist"))
    };
    assert_eq!(run(), run());
}

#[test]
fn the_pack_writes_only_the_cameras_yaw_pitch_and_dist_to_the_peer() {
    let mut r = rig(true);
    r.at(100.0, 100.0, true);
    r.at(120.0, 130.0, true);
    r.sample(Some(120.0), Some(130.0), true, 2.0);
    assert!(!r.writes.is_empty());
    for (id, prop, v) in &r.writes { assert!(id == "render::Camera:c" && ["yaw", "pitch", "dist"].contains(&prop.as_str()), "{id}.{prop}"); assert!(v.is_number(), "{id}.{prop} is written a number, never a null: {v}"); }
}

#[test]
fn a_pointer_that_appears_after_the_orbit_is_picked_up() {
    let mut r = rig(true);                       // the Orbit exists, the peer shows no Pointer yet: a read that is pending, woken when it lands
    r.at(100.0, 100.0, true);
    r.at(110.0, 100.0, true);
    assert!(close(r.cam("yaw"), 0.5 - 10.0 * 0.008), "yaw {}", r.cam("yaw"));
}

/// Over a real link the seat reads a peer's props as it subscribes to them: a read that is only made inside a setter is pending the first time, and the value (or a part of the entity) lands later. The pack reads the
/// peer through getters that hold their subscriptions from the moment an Orbit exists, so a sample is whole or none, and the camera is known before the first drag. (The manual smoke saw `home` stay null and a
/// sample with `wheel` null, and a `dist = null` written to the peer, which takes a null as "remove the prop".)
#[test]
fn a_camera_that_is_shown_after_the_orbit_is_known_before_the_first_wheel() {
    let mut r = rig_with(true, false);
    r.sample(Some(5.0), Some(5.0), false, 0.0);      // the pointer, while the camera is not shown yet
    r.show_camera();                                  // no pointer sample after it: the home has to come from the camera, not from the next sample
    r.h.write("Orbit:s", "zoom", json!({"d": 3, "seq": 99}), "person");
    for _ in 0..4 { r.h.pump(); }
    r.settle();
    assert!(close(r.cam("dist"), 10.0 * (-0.3f64).exp()), "dist {}", r.cam("dist"));
    assert!(r.writes.iter().all(|(_, _, v)| v.is_number()), "a null was written to the peer: {:?}", r.writes);
}

#[test]
fn a_sample_is_taken_when_it_is_whole_not_when_its_seq_has_landed() {
    let mut r = rig(true);
    r.seq = 1;
    r.own("render::Pointer:s", json!({"seq": 1}));                                      // the entity is there, its props not yet
    r.own("render::Pointer:s", json!({"x": 100.0, "y": 100.0, "down": true, "wheel": 0.0, "seq": 1}));   // now whole, the same seq
    r.at(110.0, 100.0, true);
    assert!(close(r.cam("yaw"), 0.5 - 10.0 * 0.008), "the press was not lost: {}", r.cam("yaw"));
}

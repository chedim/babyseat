//! `Window:main` (#1143, docs/two-minds.md): the class a mind keeps up to date with the graph — a bounded "current picture" a second mind reads.
//! The pack only DECLARES the class: `Window` is RESIDENT, so an outside write is a stored, journalled write and a rebuild keeps it (it is not a getter's value).
//! Who writes it (the local mind) and who reads it (the cloud answerer) is the peers' business; this test proves the class exists and keeps a write.
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn pack(n: &str) -> String {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../membrane/packs/{n}.c1f"));
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{n}.c1f: {e}"))
}
fn host() -> Host {
    let mut o = Options::new(None);
    o.effects = false;
    let h = Host::open(o).unwrap();
    h.load_pack("window", &pack("window")).unwrap();
    h
}
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }

#[test]
fn window_main_is_a_resident_class_whose_outside_write_a_rebuild_keeps() {
    let h = host();
    h.born("Window:main", "Window", props(json!({})), "person");
    h.write("Window:main", "summary", json!("the person is mid-task"), "person");
    h.write("Window:main", "recent", json!(["m1", "m2"]), "person");
    h.write("Window:main", "working_set", json!({"Message:7": "read"}), "person");
    h.write("Window:main", "at", json!(1234), "person");
    assert_eq!(h.get("Window:main", "summary"), json!("the person is mid-task"));
    assert_eq!(h.get("Window:main", "recent"), json!(["m1", "m2"]));
    assert_eq!(h.get("Window:main", "working_set"), json!({"Message:7": "read"}));
    // a RESIDENT write is kept by a rebuild: it is a stored outside write, not something a getter derived
    h.rebuild();
    assert_eq!(h.get("Window:main", "summary"), json!("the person is mid-task"));
    assert_eq!(h.get("Window:main", "at"), json!(1234));
}

#[test]
fn window_holds_its_props_without_a_second_declaration() {
    // another mind (the cloud answerer) can read the class another mind wrote: the class is the seat's, not the writer's
    let h = host();
    h.born("Window:main", "Window", props(json!({"summary": "s", "at": 1})), "membrama");
    assert_eq!(h.get("Window:main", "summary"), json!("s"));
    h.write("Window:main", "summary", json!("s2"), "membrama");
    assert_eq!(h.get("Window:main", "summary"), json!("s2"));
}

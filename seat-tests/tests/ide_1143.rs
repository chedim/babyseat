//! babyide, the map of the project (docs/babyide.md, `membrane/apps/babyide.c1f`, #1143): modules and their edges are READ from a fixture repository (the `IMPORT` lines, folders of packs and apps),
//! the commits and the dirty state from the text `git log` / `git status` print (written as text: the os peer's Process is not started here), and what is written on a module wins over what was derived.
mod common;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn text(p: &str) -> String { std::fs::read_to_string(repo().join(p)).unwrap_or_else(|e| panic!("{p}: {e}")) }

/// a fixture tree: two packs (b imports a and a pack the engine builds in), an app of two files (its own file imported inside, one pack and one built-in), and a docs page for `a`
fn fixture() -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("ide-fix-{}-{}", std::process::id(), common::unique()));
    for d in ["membrane/packs", "membrane/apps/x.c1f", "docs"] { std::fs::create_dir_all(root.join(d)).unwrap(); }
    let w = |p: &str, t: &str| std::fs::write(root.join(p), t).unwrap();
    w("membrane/packs/a.c1f", "PACK a 1\nIMPORT boot 1\n");
    w("membrane/packs/b.c1f", "PACK b 1\nIMPORT a 1\nIMPORT dom 1\n-- IMPORT notme 1\nBee.size getter: 1\nBee.size on-setter bee-size:\n  WHEN this.size != None:\n    this.seen = 1\nBee.name getter: 'b'\nHive.rooms getter: 2\n-- Ghost.x getter: 3\n");
    w("membrane/apps/x.c1f/x.c1f", "PACK x 1\nIMPORT b 1\nIMPORT x_view 1\n");
    w("membrane/apps/x.c1f/x_view.c1f", "PACK x_view 1\nIMPORT a 1\nIMPORT shell_view 1\n");
    w("docs/a.md", "# a\n");
    root.canonicalize().unwrap()
}
fn host() -> Host {
    let h = Host::open({ let mut o = Options::new(None); o.effects = true; o }).unwrap();
    for (n, p) in [("entity", "membrane/packs/entity.c1f"), ("boot", "membrane/packs/boot.c1f"), ("fs", "membrane/packs/fs.c1f"), ("ide", "membrane/apps/babyide.c1f/ide.c1f")] {
        h.load_pack(n, &text(p)).unwrap_or_else(|e| panic!("pack {n}: {e}"));
    }
    h.rebuild();
    cliffvm::host::boot_started(&h, &Map::new(), true);
    h.pump();
    h
}
fn until(h: &Host, what: &str, f: impl Fn() -> bool) {
    for _ in 0..1500 { h.tick(); h.pump(); if f() { return; } std::thread::sleep(std::time::Duration::from_millis(10)); }
    panic!("timed out waiting for {what}");
}
fn w(h: &Host, eid: &str, prop: &str, v: J) { h.write(eid, prop, v, "person"); h.pump(); }
fn names(v: J) -> Vec<String> { let mut o: Vec<String> = v.as_array().unwrap_or(&vec![]).iter().map(|x| x.as_str().unwrap().to_string()).collect(); o.sort(); o }
fn loaded() -> (Host, std::path::PathBuf) {
    let root = fixture();
    let h = host();
    w(&h, "IdeRepo:main", "root", json!(root.to_string_lossy()));
    until(&h, "the modules", || h.get("IdeModule:b", "imports") != J::Null && !h.get("IdeModule:x", "imports").is_null() && h.get("IdeModule:x", "imports") != json!([]));
    (h, root)
}
const LOG: &str = "@@@c3|1800000300|rebuild b\nmembrane/packs/b.c1f\ndocs/b.md\n@@@c2|1800000200|x gets a view\nmembrane/apps/x.c1f/x_view.c1f\nmembrane/packs/a.c1f\n@@@c1|1800000100|first a\nmembrane/packs/a.c1f\n";

#[test]
fn modules_are_made_from_the_folders_and_the_engine_and_peers_are_listed() {
    let (h, _r) = loaded();
    for (m, k) in [("a", "pack"), ("b", "pack"), ("x", "app"), ("cliffvm", "engine"), ("graphlink-os", "peer")] { assert_eq!(h.get(&format!("IdeModule:{m}"), "kind"), json!(k), "{m}"); }
    assert_eq!(h.get("IdeModule:cliffvm", "layer"), json!(0)); assert_eq!(h.get("IdeModule:a", "layer"), json!(1)); assert_eq!(h.get("IdeModule:x", "layer"), json!(2));
}

#[test]
fn the_edges_are_the_import_lines_with_the_engine_for_what_no_module_is() {
    let (h, _r) = loaded();
    assert_eq!(names(h.get("IdeModule:a", "imports")), ["cliffvm"], "boot is not a module of the repository: the engine builds it in");
    assert_eq!(names(h.get("IdeModule:b", "imports")), ["a", "cliffvm"], "a comment is not an import");
    assert_eq!(names(h.get("IdeModule:x", "imports")), ["a", "b", "cliffvm"], "a file of the app's own folder is not an edge");
    assert_eq!(names(h.get("IdeModule:a", "used_by")), ["b", "x"]);
    assert_eq!(names(h.get("IdeModule:cliffvm", "used_by")), ["a", "b", "x"]);
}

#[test]
fn the_state_is_stable_until_a_change_is_not_committed_and_a_written_status_wins() {
    let (h, _r) = loaded();
    assert_eq!(h.get("IdeModule:a", "state"), json!("stable"));
    w(&h, "IdeRepo:main", "status_text", json!(" M membrane/packs/b.c1f\n?? membrane/apps/x.c1f/new.c1f\n M README.md\n"));
    assert_eq!(h.get("IdeModule:b", "state"), json!("under construction"));
    assert_eq!(h.get("IdeModule:x", "state"), json!("under construction"));
    assert_eq!(h.get("IdeModule:a", "state"), json!("stable"), "a file of no module marks none");
    w(&h, "IdeModule:b", "status", json!("being rebuilt")); w(&h, "IdeModule:b", "note", json!("moves to the new door")); w(&h, "IdeModule:b", "branch", json!("main"));
    assert_eq!(h.get("IdeModule:b", "state"), json!("being rebuilt"), "the written state wins");
    w(&h, "IdeModule:a", "status", json!("parked"));
    assert_eq!(h.get("IdeModule:a", "state"), json!("parked"));
    w(&h, "IdeRepo:main", "status_text", json!(""));
    assert_eq!(h.get("IdeModule:b", "state"), json!("being rebuilt"), "it stays when the tree is clean");
    assert_eq!(h.get("IdeModule:x", "state"), json!("stable"));
}

#[test]
fn history_is_the_log_split_by_module_newest_first() {
    let (h, _r) = loaded();
    w(&h, "IdeRepo:main", "log_text", json!(LOG));
    until(&h, "the commits", || h.get("IdeCommit:c1", "subject") != J::Null);
    let hs = |m: &str| -> Vec<String> { h.get(&format!("IdeModule:{m}"), "commits").as_array().unwrap().iter().map(|c| c["h"].as_str().unwrap().to_string()).collect() };
    assert_eq!(hs("a"), ["c2", "c1"]); assert_eq!(hs("b"), ["c3"]); assert_eq!(hs("x"), ["c2"]); assert!(hs("cliffvm").is_empty());
    assert_eq!(h.get("IdeCommit:c3", "subject"), json!("rebuild b"));
    assert_eq!(h.get("IdeModule:a", "born"), json!(1800000100), "since: the oldest commit of the log, unless it was written");
    w(&h, "IdeModule:a", "since", json!(5)); assert_eq!(h.get("IdeModule:a", "born"), json!(5));
}

#[test]
fn the_docs_page_is_named_when_it_is_there_and_babyclaude_is_at_a_module_when_it_says_so() {
    let (h, _r) = loaded();
    until(&h, "the docs page", || h.get("IdeModule:a", "doc") == json!("docs/a.md"));
    assert!(h.get("IdeModule:b", "doc").is_null());
    assert_eq!(h.get("IdeWorker:claude-code", "name"), json!("babyclaude"));
    assert_eq!(h.get("IdeWorker:claude-code", "voice"), json!("Voiceprint:claude-code"));
    assert!(names(h.get("IdeModule:b", "worked_by")).is_empty());
    w(&h, "IdeWorker:claude-code", "on", json!("IdeModule:b"));
    assert_eq!(names(h.get("IdeModule:b", "worked_by")), ["babyclaude"]); assert!(names(h.get("IdeModule:a", "worked_by")).is_empty());
}

#[test]
fn the_board_is_one_read_with_the_modules_the_workers_and_the_states() {
    let (h, _r) = loaded();
    w(&h, "IdeRepo:main", "log_text", json!(LOG));
    until(&h, "the commits", || h.get("IdeCommit:c1", "subject") != J::Null);
    let d = h.get("IdeBoard:main", "data");
    let rows = d["modules"].as_array().unwrap();
    let b = rows.iter().find(|r| r["id"] == "b").unwrap();
    assert_eq!(b["kind"], "pack"); assert_eq!(b["state"], "stable"); assert_eq!(b["layer"], 1); assert_eq!(b["commits"][0]["s"], "rebuild b");
    assert_eq!(names(b["imports"].clone()), ["a", "cliffvm"]); assert_eq!(names(b["used_by"].clone()), ["x"]);
    assert_eq!(d["workers"][0]["name"], "babyclaude");
    assert_eq!(d["states"].as_array().unwrap().len(), 4);
}

#[test]
fn this_repository_reads_too() {
    let h = host();
    w(&h, "IdeRepo:main", "root", json!(repo().to_string_lossy()));
    until(&h, "pm's edges", || names(h.get("IdeModule:pm", "imports")).contains(&"boot".to_string()));
    assert_eq!(h.get("IdeModule:pm", "kind"), json!("app")); assert_eq!(h.get("IdeModule:chat", "kind"), json!("pack"));
    assert!(names(h.get("IdeModule:boot", "used_by")).contains(&"pm".to_string()));
    until(&h, "pm's docs page", || h.get("IdeModule:pm", "doc") == json!("docs/pm.md"));
}

#[test]
fn a_module_lists_its_classes_and_their_getters_and_setters_from_its_own_text() {
    let (h, _r) = loaded();
    until(&h, "the classes", || h.get("IdeModule:b", "classes") != J::Null && h.get("IdeModule:b", "classes") != json!([]));
    let cs = h.get("IdeModule:b", "classes");
    let c: Vec<String> = cs.as_array().unwrap().iter().map(|x| x["n"].as_str().unwrap().to_string()).collect();
    assert_eq!(c, ["Bee", "Hive"], "the classes in the order they appear; a comment declares none");
    assert_eq!(names(cs[0]["g"].clone()), ["name", "size"], "a getter and a setter of one property are one name");
    assert_eq!(names(cs[1]["g"].clone()), ["rooms"]);
    assert_eq!(h.get("IdeModule:a", "classes"), json!([]), "a pack with no declaration has none");
    let d = h.get("IdeBoard:main", "data");
    assert_eq!(d["modules"].as_array().unwrap().iter().find(|r| r["id"] == "b").unwrap()["classes"][0]["n"], "Bee", "the board carries them");
}

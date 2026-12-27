//! babycode, the map of the project (docs/babycode.md, `membrane/apps/babycode.c1f`, #1143): modules and their edges are READ from a fixture repository (the `IMPORT` lines, folders of packs and apps),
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
    w("membrane/packs/b.c1f", "PACK b 1\nIMPORT a 1\nIMPORT dom 1\n-- IMPORT notme 1\nBee.size getter: 1\nBee.size on-setter bee-size:\n  WHEN this.size != None:\n    this.seen = 1\nBee.name getter: 'b'\nHive.rooms getter: 2\nHive.doors lazy getter: 3\n-- Ghost.x getter: 3\n");
    w("membrane/apps/x.c1f/x.c1f", "PACK x 1\nIMPORT b 1\nIMPORT x_view 1\n");
    w("membrane/apps/x.c1f/x_view.c1f", "PACK x_view 1\nIMPORT a 1\nIMPORT shell_view 1\n");
    w("docs/a.md", "# a\n");
    root.canonicalize().unwrap()
}
fn host() -> Host {
    let h = Host::open({ let mut o = Options::new(None); o.effects = true; o }).unwrap();
    for (n, p) in [("entity", "membrane/packs/entity.c1f"), ("boot", "membrane/packs/boot.c1f"), ("fs", "membrane/packs/fs.c1f"), ("ide", "membrane/apps/babycode.c1f/ide.c1f")] {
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
    assert_eq!(d["states"].as_array().unwrap().len(), 6);
}

#[test]
fn a_planned_part_is_recorded_as_a_row_with_its_template_and_no_file_is_written() {
    let (h, root) = loaded();
    let before: Vec<_> = std::fs::read_dir(root.join("membrane/packs")).unwrap().count().to_string().into_bytes();
    w(&h, "IdeRepo:main", "plan", json!({"name": "zeta", "kind": "pack", "description": "it works", "location": "membrane/packs", "at": 1800000500}));
    until(&h, "the planned part", || h.get("IdePlan:zeta", "kind") == json!("pack"));
    let d = h.get("IdeBoard:main", "data");
    let z = d["modules"].as_array().unwrap().iter().find(|r| r["id"] == "zeta").expect("a row for the planned part");
    assert_eq!(z["state"], "planned"); assert_eq!(z["planned"], true); assert_eq!(z["kind"], "pack"); assert_eq!(z["path"], "membrane/packs");
    let k = d["kinds"].as_array().unwrap(); let pk = k.iter().find(|x| x["kind"] == "pack").unwrap();
    assert_eq!(pk["dir"], "membrane/packs"); assert_eq!(pk["template"], "PACK <name> 1\n-- <description>\n"); assert!(k.iter().any(|x| x["kind"] == "app" && x["dir"] == "membrane/apps"));
    assert_eq!(h.get("IdePlan:zeta", "template"), json!("PACK zeta 1\n-- it works\n"));
    assert!(!root.join("membrane/packs/zeta.c1f").exists(), "no file is written");
    assert_eq!(std::fs::read_dir(root.join("membrane/packs")).unwrap().count().to_string().into_bytes(), before);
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
    assert_eq!(names(cs[1]["g"].clone()), ["doors", "rooms"], "a lazy getter is a member too");
    let m = |c: &J| c["m"].as_array().unwrap().iter().map(|x| format!("{}:{}", x["n"].as_str().unwrap(), x["k"].as_str().unwrap())).collect::<Vec<_>>();
    assert_eq!(m(&cs[0]), ["name:getter", "size · getter:getter", "size · setter:setter"], "members carry their kind, sorted by name; a name with two kinds is told apart");
    assert_eq!(m(&cs[1]), ["doors:lazy getter", "rooms:getter"]);
    let st = h.get("IdeBoard:main", "data")["structures"].clone();
    assert_eq!(st["project"]["groups"][0]["label"], "All"); assert_eq!(st["project"]["groups"][1]["label"], "what's new"); assert_eq!(st["project"]["groups"][1]["f"], "nw"); assert_eq!(st["project"]["groups"][2]["label"], "being worked on"); assert_eq!(st["part"]["groups"][0]["key"], "classes"); assert_eq!(st["class"]["groups"][3]["label"], "setters");
    assert_eq!(h.get("IdeModule:a", "classes"), json!([]), "a pack with no declaration has none");
    let d = h.get("IdeBoard:main", "data");
    assert_eq!(d["modules"].as_array().unwrap().iter().find(|r| r["id"] == "b").unwrap()["classes"][0]["n"], "Bee", "the board carries them");
}

/// a real git repository over the fixture: a tag, then a commit that touches `a`, then an uncommitted change to `b`; the app `x` is untouched since the tag
fn git(root: &std::path::Path, args: &[&str]) -> String {
    let o = std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(args).current_dir(root).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).to_string()
}

#[test]
fn a_module_untouched_since_the_latest_release_tag_is_shipping_and_what_changed_since_is_not() {
    let root = fixture();
    git(&root, &["init", "-q"]); git(&root, &["add", "-A"]); git(&root, &["commit", "-q", "-m", "first"]); git(&root, &["tag", "v1.0.0"]);
    std::fs::write(root.join("membrane/packs/a.c1f"), "PACK a 1\nIMPORT boot 1\n-- changed\n").unwrap(); git(&root, &["commit", "-q", "-am", "a changes"]);
    std::fs::write(root.join("membrane/packs/b.c1f"), "PACK b 1\nIMPORT a 1\n-- not committed\n").unwrap();
    let h = host();
    w(&h, "IdeRepo:main", "root", json!(root.to_string_lossy()));
    until(&h, "the modules", || h.get("IdeModule:x", "imports") != J::Null && h.get("IdeModule:x", "imports") != json!([]));
    w(&h, "IdeRepo:main", "status_text", json!(git(&root, &["status", "--porcelain"])));
    w(&h, "IdeRepo:main", "tag_text", json!(git(&root, &["describe", "--tags", "--abbrev=0"])));
    w(&h, "IdeRepo:main", "rel_text", json!(git(&root, &["diff", "--name-only", "v1.0.0"])));
    until(&h, "the states", || h.get("IdeModule:x", "state") == json!("shipping"));
    assert_eq!(h.get("IdeModule:x", "state"), json!("shipping"), "untouched since the tag and clean");
    assert_eq!(h.get("IdeModule:a", "state"), json!("stable"), "committed since the tag: not shipping");
    assert_eq!(h.get("IdeModule:b", "state"), json!("under construction"), "an uncommitted change wins");
    assert_eq!(h.get("IdeModule:cliffvm", "state"), json!("stable"), "the engine has no file here: unmarked");
    assert_eq!(h.get("IdeModule:graphlink-fs", "state"), json!("stable"), "a peer too");
    w(&h, "IdeModule:x", "status", json!("parked")); assert_eq!(h.get("IdeModule:x", "state"), json!("parked"), "a written status wins");
    let d = h.get("IdeBoard:main", "data"); assert!(d["states"].as_array().unwrap().iter().any(|x| x == "shipping"), "the board lists the state");
}

#[test]
fn with_no_release_tag_nothing_is_shipping() {
    let root = fixture();
    git(&root, &["init", "-q"]); git(&root, &["add", "-A"]); git(&root, &["commit", "-q", "-m", "first"]);
    let h = host(); w(&h, "IdeRepo:main", "root", json!(root.to_string_lossy()));
    until(&h, "the modules", || h.get("IdeModule:x", "imports") != J::Null && h.get("IdeModule:x", "imports") != json!([]));
    w(&h, "IdeRepo:main", "status_text", json!("")); w(&h, "IdeRepo:main", "tag_text", json!("")); w(&h, "IdeRepo:main", "rel_text", json!(""));
    assert_eq!(h.get("IdeModule:x", "state"), json!("stable"));
}

#[test]
fn plans_drive_the_progress_of_their_part_a_written_progress_wins_and_the_row_says_how_many_plans_are_left() {
    let (h, _r) = loaded();
    let row = |id: &str| h.get("IdeBoard:main", "data")["modules"].as_array().unwrap().iter().find(|r| r["id"] == id).cloned().unwrap_or_else(|| panic!("row {id}"));
    assert!(row("a")["progress"].is_null(), "no plans, no written progress: unset");
    assert!(row("a")["plans_left"].is_null() || row("a")["plans_left"] == 0);
    for i in 0..10 { w(&h, "IdeRepo:main", "plan", json!({"name": format!("p{i}"), "kind": "pack", "description": "d", "location": "a", "at": 1800000500 + i})); }
    until(&h, "ten plans", || h.get("IdePlan:p9", "kind") == json!("pack"));
    assert_eq!(row("a")["progress"].as_f64(), Some(0.0), "ten plans, none done");
    assert_eq!(row("a")["plans_left"].as_f64(), Some(10.0));
    for i in 0..4 { w(&h, &format!("IdePlan:p{i}"), "done", json!(true)); w(&h, &format!("IdePlan:p{i}"), "done_at", json!(1800000900 + i)); }
    until(&h, "four done", || row("a")["plans_left"].as_f64() == Some(6.0));
    assert_eq!(row("a")["progress"].as_f64(), Some(0.4), "4 of 10 done");
    assert_eq!(row("a")["plans_since"].as_f64(), Some(1800000504.0), "the oldest plan still open");
    assert_eq!(row("p0")["done"], json!(true)); assert_eq!(row("p0")["done_at"].as_f64(), Some(1800000900.0)); assert!(row("p5")["done"].is_null() || row("p5")["done"] == json!(false));
    assert!(row("b")["progress"].is_null(), "another part has no plans");
    w(&h, "IdeModule:a", "progress", json!(0.9));
    until(&h, "the written one", || row("a")["progress"].as_f64() == Some(0.9));
    assert_eq!(row("a")["plans_left"].as_f64(), Some(6.0), "the count is still the plans'");
}

#[test]
fn the_whats_new_field_is_new_when_a_news_line_is_newer_than_when_he_last_opened_the_part() {
    let (h, _r) = loaded();
    let nw = |id: &str| h.get("IdeBoard:main", "data")["modules"].as_array().unwrap().iter().find(|r| r["id"] == id).unwrap()["news"].clone();
    assert!(nw("a").is_null() || nw("a") == json!(""), "no news: not new");
    w(&h, "IdeModule:a", "news", json!([{"what": "a gets a door", "when": 1800000600}]));
    until(&h, "new", || nw("a") == json!("new"));
    w(&h, "IdeModule:a", "seen_at", json!(1800000700));
    until(&h, "seen", || nw("a") != json!("new"));
    w(&h, "IdeModule:a", "news", json!([{"what": "a gets a door", "when": 1800000600}, {"what": "and a window", "when": 1800000800}]));
    until(&h, "new again", || nw("a") == json!("new"));
    assert!(nw("b").is_null() || nw("b") == json!(""), "another part is untouched");
}

#[test]
fn a_row_never_carries_a_null_with_a_reason_for_what_is_absent_the_page_reads_a_plain_null() {
    // the live page lit every tile: an absent activity travelled as {"$null": "absent: ..."}, which is a truthy object in the page
    let (h, _r) = loaded();
    let rows = h.get("IdeBoard:main", "data")["modules"].clone();
    for r in rows.as_array().unwrap() {
        for k in ["activity", "progress", "plans_since", "done", "done_at"] {
            let v = &r[k];
            assert!(!v.is_object(), "row {} field {k} is {v}: an absent value must be a plain null", r["id"]);
        }
    }
}

//! The record of the rounds (docs/reactor.md, "The record of the rounds, and the Timeline page"): the answer of a stage writes one `Round:<reactor>:<n>` row; a fork's rows name their parent; old rows are retired by the sweep; the class is not exported.
mod common;
use cliffvm::fields::LinkVal;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn host() -> Host {
    let store = std::env::temp_dir().join(format!("round-rows-{}-{}.sqlite3", std::process::id(), common::unique()));
    let mut o = Options::new(Some(store.to_string_lossy().to_string()));
    o.effects = true;
    let h = Host::open(o).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    h.load_app(&root.join("membrane/packs/boot.c1f"), true).unwrap();
    for n in ["cron", "fs", "peer", "llm_peer", "semtext", "fetch", "mentions", "link", "reactor"] { h.load_pack(n, &std::fs::read_to_string(root.join(format!("membrane/packs/{n}.c1f"))).unwrap()).unwrap(); }
    h.load_pack("probe", "PACK probe 1\nIMPORT reactor 1\nProbe.rows getter: [x['eid'] for x in sort_by([{'eid': r.eid, 'n': r.n} for r in instances('Round')], 'n')]\n").unwrap();
    h.rebuild();
    cliffvm::host::boot_started(&h, &Map::new(), true);
    h.pump();
    h.born("Probe:main", "Probe", props(json!({})), "person");
    h.pump();
    h
}
fn two(h: &Host) {
    h.born("Peer:local", "Peer", props(json!({"staged": true})), "person");
    h.born("Peer:claude", "Peer", props(json!({"staged": true})), "person");
    h.born("Thing:a", "Thing", props(json!({"n": 1, "m": 0})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "returns": "text"})), "person");
    h.pump();
}
fn sayns(h: &Host, ns: &str, rid: &str, list: J) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!("done")); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!("stop"));
    h.feed_val(&format!("{ns}::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.feed_val(&format!("{ns}::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": list.to_string()}))), 1.0);
    h.pump();
}
fn say(h: &Host, rid: &str, list: J) { sayns(h, "claude", rid, list) }
fn rows(h: &Host) -> Vec<String> { h.get("Probe:main", "rows").as_array().cloned().unwrap_or_default().iter().filter_map(|v| v.as_str().map(str::to_string)).collect() }

#[test]
fn each_answered_stage_writes_one_row_in_order_with_its_stage_exit_edits_and_time() {
    let h = host();
    two(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
    say(&h, "Reactor-1-2", json!([["the person wants n to be 5", "", ""]]));
    say(&h, "Reactor-1-3", json!([["${'Thing:a'}['n'] == '99'", "600", "", ""]]));
    say(&h, "Reactor-1-4", json!([["Thing:a", "n", "5", ""]]));
    let r = rows(&h);
    assert_eq!(r, vec!["Round:Reactor:1:1", "Round:Reactor:1:2", "Round:Reactor:1:3", "Round:Reactor:1:4"], "one row per answer, in order");
    let stages: Vec<J> = r.iter().map(|k| h.get(k, "stage")).collect();
    assert_eq!(stages, vec![json!("examine"), json!("think"), json!("predict"), json!("edit")]);
    assert_eq!(h.get(&r[0], "exit"), json!("think"), "the stage it moved to");
    assert_eq!(h.get(&r[0], "reactor"), json!("Reactor:1"));
    assert_eq!(h.get(&r[1], "note"), json!("the person wants n to be 5"), "what the think stage said it was doing");
    assert_eq!(h.get(&r[3], "edits"), json!(["Thing:a"]), "the entities it wrote");
    assert!(h.get(&r[3], "took").as_f64().unwrap() >= 0.0 && h.get(&r[3], "at").as_f64().unwrap() > 0.0);
    assert_eq!(h.get(&r[0], "parent"), json!(""), "nobody started the chat's own reactor");
    assert_eq!(h.get(&r[0], "ends"), json!(false));
}

#[test]
fn a_refused_answer_is_a_row_with_the_reason_cut_short_and_a_note_is_cut_to_120_characters() {
    let h = host();
    two(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
    let long = "x".repeat(300);
    say(&h, "Reactor-1-2", json!([[long, "", ""]]));
    let k = &rows(&h)[1];
    assert_eq!(h.get(k, "note").as_str().unwrap().len(), 120);
    say(&h, "Reactor-1-3", json!(["not a call"]));
    let r = rows(&h);
    let refused = h.get(r.last().unwrap(), "refused");
    assert!(refused.as_str().map(|s| !s.is_empty() && s.len() <= 120).unwrap_or(false), "the refusal is on the row, short: {refused}");
}

#[test]
fn a_fork_writes_its_own_rows_and_they_name_the_reactor_that_started_it() {
    let h = host();
    two(&h);
    for (i, a) in [json!([["Thing:a", "", ""]]), json!([["look", "", ""]]), json!([["${'Thing:a'}['n'] == '99'", "600", "", ""]]), json!([["Thing:a", "m", "1", ""]])].iter().enumerate() { say(&h, &format!("Reactor-1-{}", i + 1), a.clone()); }
    say(&h, "Reactor-1-5", json!([["watch n", "Peer:local", "Thing:a", ""]]));
    sayns(&h, "local", "Reactor-fork-Reactor-1-5-0-1", json!([]));
    let kid = rows(&h).into_iter().find(|k| k.starts_with("Round:Reactor:fork-")).expect("the fork's row");
    assert_eq!(h.get(&kid, "parent"), json!("Reactor:1"), "the reactor that started it");
    assert_eq!(h.get(&kid, "reactor"), json!("Reactor:fork-Reactor-1-5-0"));
}

#[test]
fn rows_older_than_the_keep_are_retired_by_the_sweep_and_new_ones_stay() {
    let h = host();
    two(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
    assert_eq!(rows(&h), vec!["Round:Reactor:1:1"]);
    h.born("Round:old:1", "Round", props(json!({"reactor": "old", "n": 0, "stage": "think", "at": 1.0})), "person");
    h.pump();
    assert_eq!(rows(&h), vec!["Round:Reactor:1:1"], "the row older than a day is retired at once (the list is read again when a Round is born or a Reactor is born or retired); the new one stays");
    h.born("Round:late:1", "Round", props(json!({"reactor": "late", "n": 0, "stage": "think", "at": h.now() - 3600.0})), "person");
    h.pump();
    assert_eq!(rows(&h).len(), 2, "an hour old is kept");
}

#[test]
fn the_class_is_not_exported_to_any_peer() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for e in std::fs::read_dir(root.join("membrane/packs")).unwrap() {
        let p = e.unwrap().path();
        if p.extension().map(|x| x == "c1f").unwrap_or(false) {
            let t = std::fs::read_to_string(&p).unwrap();
            assert!(!t.lines().any(|l| l.trim() == "EXPORT Round" || l.trim().starts_with("EXPORT Round ")), "{} exports Round", p.display());
        }
    }
}

/// the Timeline page asks the seat with ONE expression (`TimelineView.code`, timeline_view.c1f): run here as a getter, it gives the seat's clock and the rows, oldest first, with the names the page reads
#[test]
fn the_expression_the_timeline_page_sends_reads_the_rows() {
    let h = host();
    two(&h);
    say(&h, "Reactor-1-1", json!([["Thing:a", "", ""]]));
    say(&h, "Reactor-1-2", json!([["the person wants n to be 5", "", ""]]));
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let page = std::fs::read_to_string(root.join("membrane/apps/barest.c1f/timeline_view.c1f")).unwrap();
    let line = page.lines().find(|l| l.starts_with("TimelineView.code getter: \"")).expect("the code getter");
    let code = line.trim_start_matches("TimelineView.code getter: \"").trim_end_matches('"');
    h.load_pack("probe2", &format!("PACK probe2 1\nIMPORT reactor 1\nProbe2.page getter: {code}\n")).unwrap();
    h.rebuild();
    h.born("Probe2:main", "Probe2", props(json!({})), "person");
    h.pump();
    let v = h.get("Probe2:main", "page");
    assert!(v["now"].as_f64().unwrap() > 0.0, "{v}");
    let r = v["rows"].as_array().expect("rows");
    assert_eq!(r.len(), 2);
    assert_eq!(r[0]["k"], json!("Round:Reactor:1:1")); assert_eq!(r[0]["s"], json!("examine")); assert_eq!(r[0]["r"], json!("Reactor:1")); assert_eq!(r[0]["x"], json!("think"));
    assert_eq!(r[1]["note"], json!("the person wants n to be 5"));
    for k in ["k", "r", "n", "p", "s", "at", "took", "x", "e", "ed", "f", "note"] { assert!(r[0].get(k).is_some(), "the page reads {k}"); }
}

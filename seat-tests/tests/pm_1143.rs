//! The project manager (docs/pm.md, `membrane/apps/pm.c1f`, #1143): Project, PmTask, Milestone and Sprint as entities, the one write door of a task's status (`to`) and the getters
//! that read the graph. The packs run in the host on a FAKE CLOCK (a settable time: nothing sleeps); every check is a write and a read through the entities.
mod common;

use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn text(p: &str) -> String { std::fs::read_to_string(repo().join(p)).unwrap_or_else(|e| panic!("{p}: {e}")) }

const DAY: f64 = 86400.0;
const T0: f64 = 1_800_000_000.0;

pub struct Clock(Arc<AtomicU64>);
impl Clock {
    fn set(&self, t: f64) { self.0.store(t.to_bits(), Ordering::SeqCst); }
}

/// a host with the entity, boot and pm packs on a fake clock that starts at T0
fn seat() -> (Host, Clock) { let (h, c) = unbooted(); boot(&h); (h, c) }
/// the same host before the seat has started (a test makes what the seat already holds, then boots)
fn unbooted() -> (Host, Clock) {
    let c = Clock(Arc::new(AtomicU64::new(0)));
    c.set(T0);
    let cc = c.0.clone();
    let h = Host::open({ let mut o = Options::new(None); o.effects = false; o.clock = Box::new(move || f64::from_bits(cc.load(Ordering::SeqCst))); o }).unwrap();
    for (n, p) in [("entity", "membrane/packs/entity.c1f"), ("boot", "membrane/packs/boot.c1f"), ("pm", "membrane/apps/pm.c1f/pm.c1f")] {
        h.load_pack(n, &text(p)).unwrap_or_else(|e| panic!("pack {n}: {e}"));
    }
    h.rebuild();
    (h, c)
}
fn boot(h: &Host) { cliffvm::host::boot_started(h, &Map::new(), true); h.pump(); }
/// the host loop ticks every second: move the fake clock, tick, settle
fn go(h: &Host, c: &Clock, t: f64) { c.set(t); h.tick(); h.pump(); }
fn put(h: &Host, eid: &str, cls: &str, p: J) {
    if !h.snapshot().contains_key(eid) { h.born(eid, cls, Map::new(), "person"); }
    for (k, v) in p.as_object().unwrap() { h.write(eid, k, v.clone(), "person"); }
    h.pump();
}
fn w(h: &Host, eid: &str, prop: &str, v: J) { h.write(eid, prop, v, "person"); h.pump(); }
fn task(h: &Host, key: &str, p: J) { put(h, &format!("PmTask:memo:{key}"), "PmTask", p); }
fn t(key: &str) -> String { format!("PmTask:memo:{key}") }
fn get(h: &Host, eid: &str, p: &str) -> J { h.get(eid, p) }
fn status(h: &Host, key: &str) -> J { get(h, &t(key), "state") }
fn mv(h: &Host, key: &str, to: &str) { w(h, &t(key), "to", json!(to)); }

#[test]
fn a_task_with_no_status_is_todo_and_a_project_with_none_is_planned() {
    let (h, _c) = seat();
    task(&h, "a", json!({"title": "A", "project": "Project:memo"}));
    put(&h, "Project:home", "Project", json!({"title": "Home"}));
    assert_eq!(status(&h, "a"), json!("todo"));
    assert_eq!(get(&h, "Project:home", "state"), json!("planned"));
}

#[test]
fn a_move_writes_the_status_and_clears_the_refusal() {
    let (h, _c) = seat();
    task(&h, "a", json!({"title": "A"}));
    mv(&h, "a", "doing");
    assert_eq!(status(&h, "a"), json!("doing"));
    assert!(get(&h, &t("a"), "refused").is_null(), "a good move leaves no refusal");
    mv(&h, "a", "banana");
    assert_eq!(status(&h, "a"), json!("doing"), "an unknown status moves nothing");
    assert!(get(&h, &t("a"), "refused").as_str().unwrap_or("").contains("todo doing blocked done"), "{:?}", get(&h, &t("a"), "refused"));
    mv(&h, "a", "done");
    assert!(get(&h, &t("a"), "refused").is_null(), "the next good move clears the refusal");
}

#[test]
fn moving_to_the_state_it_has_is_refused() {
    let (h, _c) = seat();
    task(&h, "a", json!({}));
    mv(&h, "a", "todo");
    assert!(get(&h, &t("a"), "refused").as_str().unwrap_or("").contains("already"), "{:?}", get(&h, &t("a"), "refused"));
}

#[test]
fn a_blocked_task_needs_a_blocker_an_open_task_or_a_reason() {
    let (h, _c) = seat();
    task(&h, "a", json!({})); task(&h, "b", json!({}));
    mv(&h, "a", "blocked");
    assert_eq!(status(&h, "a"), json!("todo"));
    assert!(get(&h, &t("a"), "refused").as_str().unwrap_or("").contains("blocker"), "{:?}", get(&h, &t("a"), "refused"));
    // an open task in blocked_by is a blocker
    w(&h, &t("a"), "blocked_by", json!([t("b")]));
    mv(&h, "a", "blocked");
    assert_eq!(status(&h, "a"), json!("blocked"));
    // a done task is none: a reason is
    task(&h, "c", json!({}));
    mv(&h, "b", "done");
    w(&h, &t("c"), "blocked_by", json!([t("b")]));
    mv(&h, "c", "blocked");
    assert_eq!(status(&h, "c"), json!("todo"), "a finished blocker blocks nothing");
    w(&h, &t("c"), "reason", json!("waiting for the vendor"));
    mv(&h, "c", "blocked");
    assert_eq!(status(&h, "c"), json!("blocked"));
}

#[test]
fn doing_and_done_are_refused_while_a_blocker_is_open() {
    let (h, _c) = seat();
    task(&h, "a", json!({})); task(&h, "b", json!({"blocked_by": [t("a")]}));
    mv(&h, "b", "doing");
    assert_eq!(status(&h, "b"), json!("todo"));
    assert!(get(&h, &t("b"), "refused").as_str().unwrap_or("").contains(&t("a")), "names the blocker: {:?}", get(&h, &t("b"), "refused"));
    mv(&h, "b", "done");
    assert_eq!(status(&h, "b"), json!("todo"));
    mv(&h, "a", "done");
    mv(&h, "b", "doing");
    assert_eq!(status(&h, "b"), json!("doing"), "the blocker is done: the move goes through");
}

#[test]
fn done_stamps_the_finish_time_from_the_clock_and_leaving_done_clears_it() {
    let (h, c) = seat();
    task(&h, "a", json!({}));
    go(&h, &c, T0 + 100.0);
    mv(&h, "a", "done");
    assert_eq!(get(&h, &t("a"), "finished").as_f64(), Some(T0 + 100.0));
    go(&h, &c, T0 + 500.0);
    mv(&h, "a", "doing");
    assert!(get(&h, &t("a"), "finished").is_null());
}

#[test]
fn blockers_blocks_and_the_chain_follow_the_graph() {
    let (h, _c) = seat();
    task(&h, "a", json!({})); task(&h, "b", json!({"blocked_by": [t("a")]})); task(&h, "c", json!({"blocked_by": [t("b")]}));
    assert_eq!(get(&h, &t("c"), "blockers"), json!([t("b")]));
    assert_eq!(get(&h, &t("a"), "blocks"), json!([t("b")]));
    let mut chain: Vec<String> = serde_json::from_value(get(&h, &t("c"), "chain")).unwrap();
    chain.sort();
    assert_eq!(chain, vec![t("a"), t("b")], "c waits on b, and b on a");
    assert_eq!(get(&h, &t("a"), "ready"), json!(true));
    assert_eq!(get(&h, &t("c"), "ready"), json!(false));
    mv(&h, "a", "done");
    assert_eq!(get(&h, &t("c"), "chain"), json!([t("b")]), "a finished task leaves the chain");
    assert_eq!(get(&h, &t("b"), "ready"), json!(true));
}

#[test]
fn a_cycle_in_blocked_by_is_listed_and_stops() {
    let (h, _c) = seat();
    task(&h, "a", json!({"blocked_by": [t("b")]})); task(&h, "b", json!({"blocked_by": [t("a")]}));
    let mut chain: Vec<String> = serde_json::from_value(get(&h, &t("a"), "chain")).unwrap();
    chain.sort();
    assert_eq!(chain, vec![t("a"), t("b")]);
}

#[test]
fn a_task_is_overdue_while_open_and_past_its_due() {
    let (h, c) = seat();
    task(&h, "a", json!({"due": T0 + DAY})); task(&h, "n", json!({}));
    assert_eq!(get(&h, &t("a"), "overdue"), json!(false));
    go(&h, &c, T0 + 2.0 * DAY);
    assert_eq!(get(&h, &t("a"), "overdue"), json!(true));
    assert_eq!(get(&h, &t("n"), "overdue"), json!(false), "no due is never late");
    mv(&h, "a", "done");
    assert_eq!(get(&h, &t("a"), "overdue"), json!(false), "a finished task is not late");
}

#[test]
fn a_project_counts_its_tasks_and_says_its_progress() {
    let (h, c) = seat();
    put(&h, "Project:memo", "Project", json!({"title": "Memo", "status": "active"}));
    assert_eq!(get(&h, "Project:memo", "progress").as_f64(), Some(0.0), "no task: no progress, not a divide by zero");
    for k in ["a", "b", "c", "d"] { task(&h, k, json!({"project": "Project:memo"})); }
    task(&h, "other", json!({"project": "Project:elsewhere"}));
    mv(&h, "a", "done"); mv(&h, "b", "doing");
    assert_eq!(get(&h, "Project:memo", "total"), json!(4));
    assert_eq!(get(&h, "Project:memo", "done_count"), json!(1));
    assert_eq!(get(&h, "Project:memo", "open_count"), json!(3));
    assert_eq!(get(&h, "Project:memo", "progress").as_f64(), Some(0.25));
    w(&h, &t("c"), "due", json!(T0 + 10.0));
    go(&h, &c, T0 + 20.0);
    assert_eq!(get(&h, "Project:memo", "overdue"), json!([t("c")]));
}

#[test]
fn the_next_task_is_the_ready_todo_with_the_earliest_due() {
    let (h, _c) = seat();
    put(&h, "Project:memo", "Project", json!({}));
    assert!(get(&h, "Project:memo", "next_task").is_null(), "nothing to take");
    task(&h, "late", json!({"project": "Project:memo", "due": T0 + 9.0 * DAY}));
    task(&h, "nodue", json!({"project": "Project:memo"}));
    task(&h, "soon", json!({"project": "Project:memo", "due": T0 + DAY}));
    task(&h, "waits", json!({"project": "Project:memo", "due": T0 + 1.0, "blocked_by": [t("late")]}));
    task(&h, "going", json!({"project": "Project:memo", "due": T0 + 2.0, "status": "doing"}));
    assert_eq!(get(&h, "Project:memo", "next_task"), json!(t("soon")), "a blocked or started task is not next; no due comes last");
    mv(&h, "soon", "done");
    assert_eq!(get(&h, "Project:memo", "next_task"), json!(t("late")));
}

#[test]
fn a_milestone_reads_its_tasks_and_is_late_past_its_due_until_done() {
    let (h, c) = seat();
    put(&h, "Milestone:memo:beta", "Milestone", json!({"title": "Beta", "due": T0 + DAY}));
    task(&h, "a", json!({"milestone": "Milestone:memo:beta"})); task(&h, "b", json!({"milestone": "Milestone:memo:beta"}));
    assert_eq!(get(&h, "Milestone:memo:beta", "total"), json!(2));
    assert_eq!(get(&h, "Milestone:memo:beta", "state"), json!("open"));
    assert_eq!(get(&h, "Milestone:memo:beta", "late"), json!(false));
    go(&h, &c, T0 + 2.0 * DAY);
    assert_eq!(get(&h, "Milestone:memo:beta", "late"), json!(true));
    mv(&h, "a", "done");
    assert_eq!(get(&h, "Milestone:memo:beta", "progress").as_f64(), Some(0.5));
    mv(&h, "b", "done");
    assert_eq!(get(&h, "Milestone:memo:beta", "state"), json!("done"));
    assert_eq!(get(&h, "Milestone:memo:beta", "late"), json!(false));
}

#[test]
fn a_sprints_burndown_steps_down_at_each_finish_and_ideal_is_a_straight_line() {
    let (h, c) = seat();
    let (s, e) = (T0, T0 + 10.0 * DAY);
    put(&h, "Sprint:memo:s1", "Sprint", json!({"title": "S1", "start": s, "end": e}));
    task(&h, "a", json!({"sprint": "Sprint:memo:s1", "estimate": 5}));
    task(&h, "b", json!({"sprint": "Sprint:memo:s1", "estimate": 3}));
    task(&h, "c", json!({"sprint": "Sprint:memo:s1"}));
    assert_eq!(get(&h, "Sprint:memo:s1", "total").as_f64(), Some(8.0), "no estimate counts 0");
    go(&h, &c, T0 + 2.0 * DAY); mv(&h, "a", "done");
    go(&h, &c, T0 + 5.0 * DAY); mv(&h, "b", "done");
    go(&h, &c, T0 + 6.0 * DAY);
    assert_eq!(get(&h, "Sprint:memo:s1", "remaining").as_f64(), Some(0.0));
    assert_eq!(get(&h, "Sprint:memo:s1", "done_est").as_f64(), Some(8.0));
    let b = get(&h, "Sprint:memo:s1", "burndown");
    let pts: Vec<(f64, f64, f64)> = b.as_array().unwrap().iter().map(|p| (p["t"].as_f64().unwrap(), p["ideal"].as_f64().unwrap(), p["actual"].as_f64().unwrap())).collect();
    let want = [(s, 8.0, 8.0), (T0 + 2.0 * DAY, 6.4, 3.0), (T0 + 5.0 * DAY, 4.0, 0.0), (e, 0.0, 0.0)];
    assert_eq!(pts.len(), want.len(), "{b}");
    for (g, x) in pts.iter().zip(want.iter()) { assert!((g.0 - x.0).abs() < 1e-6 && (g.1 - x.1).abs() < 1e-6 && (g.2 - x.2).abs() < 1e-6, "{g:?} vs {x:?} in {b}"); }
}

#[test]
fn a_sprint_with_no_dates_has_no_burndown() {
    let (h, _c) = seat();
    put(&h, "Sprint:memo:s2", "Sprint", json!({"title": "S2"}));
    assert_eq!(get(&h, "Sprint:memo:s2", "burndown"), json!([]));
}

#[test]
fn the_board_data_is_one_value_with_a_row_per_entity_made_at_the_start() {
    let (h, _c) = seat();
    put(&h, "Project:memo", "Project", json!({"title": "Memo", "status": "active"}));
    put(&h, "Milestone:memo:beta", "Milestone", json!({"title": "Beta", "project": "Project:memo", "due": T0 + DAY}));
    put(&h, "Sprint:memo:s1", "Sprint", json!({"title": "S1", "project": "Project:memo", "start": T0, "end": T0 + DAY}));
    task(&h, "a", json!({"title": "A", "project": "Project:memo", "milestone": "Milestone:memo:beta", "owner": "ann", "estimate": 3, "labels": ["x"]}));
    task(&h, "b", json!({"project": "Project:memo", "blocked_by": [t("a")]}));
    mv(&h, "a", "doing");
    let d = get(&h, "PmBoard:main", "data");
    assert_eq!(d["projects"][0]["id"], json!("Project:memo"));
    assert_eq!(d["projects"][0]["title"], json!("Memo"));
    assert_eq!(d["projects"][0]["total"], json!(2));
    let rows = d["tasks"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{d}");
    let a = rows.iter().find(|r| r["id"] == json!(t("a"))).unwrap();
    assert_eq!((a["state"].as_str(), a["owner"].as_str(), a["project"].as_str(), a["milestone"].as_str(), a["blockers"].as_i64()), (Some("doing"), Some("ann"), Some("Project:memo"), Some("Milestone:memo:beta"), Some(0)));
    assert_eq!(a["labels"], json!(["x"]));
    let b = rows.iter().find(|r| r["id"] == json!(t("b"))).unwrap();
    assert_eq!((b["title"].as_str(), b["blockers"].as_i64()), (Some(t("b").as_str()), Some(1)), "a task with no title shows its id; an open blocker is counted");
    assert_eq!(d["milestones"][0]["total"], json!(1));
    assert_eq!(d["milestones"][0]["project"], json!("Project:memo"));
    assert_eq!(d["sprints"][0]["id"], json!("Sprint:memo:s1"));
}

#[test]
fn the_start_makes_project_memo_with_a_task_for_each_goal_the_seat_has() {
    let (h, _c) = unbooted();
    put(&h, "Goal:ship", "Goal", json!({"text": "Ship the release", "status": "open"}));
    put(&h, "Goal:old", "Goal", json!({"text": "Old thing", "status": "closed"}));
    put(&h, "Goal:later", "Goal", json!({"text": "Later", "status": "parked"}));
    boot(&h);
    assert_eq!(get(&h, "Project:memo", "title"), json!("Memo"));
    assert_eq!(get(&h, "Project:memo", "state"), json!("active"));
    assert_eq!(get(&h, "Project:memo", "total"), json!(3));
    assert_eq!(get(&h, "PmTask:memo:ship", "title"), json!("Ship the release"));
    assert_eq!(get(&h, "PmTask:memo:ship", "state"), json!("todo"));
    assert_eq!(get(&h, "PmTask:memo:old", "state"), json!("done"), "a closed goal is a done task");
    assert_eq!(get(&h, "PmTask:memo:later", "labels"), json!(["parked"]));
    assert_eq!(get(&h, "Project:memo", "done_count"), json!(1));
}

#[test]
fn a_seat_with_no_goals_gets_the_empty_project_memo() {
    let (h, _c) = seat();
    assert_eq!(get(&h, "Project:memo", "state"), json!("active"));
    assert_eq!(get(&h, "Project:memo", "total"), json!(0));
}

#[test]
fn a_second_start_changes_nothing_the_person_edited() {
    let (h, _c) = unbooted();
    put(&h, "Goal:ship", "Goal", json!({"text": "Ship", "status": "open"}));
    boot(&h);
    w(&h, "PmTask:memo:ship", "title", json!("Ship it for real"));
    w(&h, "Project:memo", "status", json!("paused"));
    put(&h, "Goal:new", "Goal", json!({"text": "New", "status": "open"}));
    boot(&h);
    assert_eq!(get(&h, "PmTask:memo:ship", "title"), json!("Ship it for real"));
    assert_eq!(get(&h, "Project:memo", "state"), json!("paused"));
    assert!(get(&h, "PmTask:memo:new", "title").is_null(), "the seed ran once: a goal made later is not copied");
}

//! The project manager (docs/pm.md, `membrane/apps/pm.c1f`, #1143): Project, PmTask, Milestone and Sprint as entities, the one write door of a task's status (`to`) and the getters
//! that read the graph. The packs run in the host on a FAKE CLOCK (a settable time: nothing sleeps); every check is a write and a read through the entities.
mod common;

use cliffvm::fields::LinkVal;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn text(p: &str) -> String { std::fs::read_to_string(repo().join(p)).unwrap_or_else(|e| panic!("{p}: {e}")) }

extern "C" { fn tzset(); }
/// UTC for the whole process, so a calendar day is the same on every machine
fn zone() { static ONCE: std::sync::Once = std::sync::Once::new(); ONCE.call_once(|| { std::env::set_var("TZ", "UTC"); unsafe { tzset(); } }); }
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
    zone();
    let c = Clock(Arc::new(AtomicU64::new(0)));
    c.set(T0);
    let cc = c.0.clone();
    let h = Host::open({ let mut o = Options::new(None); o.effects = false; o.clock = Box::new(move || f64::from_bits(cc.load(Ordering::SeqCst))); o }).unwrap();
    for (n, p) in [("entity", "membrane/packs/entity.c1f"), ("boot", "membrane/packs/boot.c1f"), ("door", "membrane/packs/door.c1f"), ("semtext", "membrane/packs/semtext.c1f"), ("chat", "membrane/packs/chat.c1f"), ("cron", "membrane/packs/cron.c1f"), ("fs", "membrane/packs/fs.c1f"), ("fetch", "membrane/packs/fetch.c1f"), ("pm", "membrane/apps/pm.c1f/pm.c1f"), ("pm_export", "membrane/apps/pm.c1f/pm_export.c1f"), ("pm_github", "membrane/apps/pm.c1f/pm_github.c1f"), ("pm_digest", "membrane/apps/pm.c1f/pm_digest.c1f")] {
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

// ---- the export ----
fn lines(v: J) -> Vec<String> { v.as_str().unwrap_or("").lines().map(|l| l.to_string()).collect() }
fn export_world() -> (Host, Clock) {
    let (h, c) = seat();
    put(&h, "Project:demo", "Project", json!({"title": "Demo", "status": "active"}));
    let d = "Project:demo";
    task(&h, "a", json!({"title": "Write docs", "project": d, "owner": "ann", "due": T0 + 3.0 * DAY, "estimate": 5, "labels": ["doc"]}));
    task(&h, "b", json!({"title": "Late, thing; with \\ chars", "project": d, "due": T0 - 2.0 * DAY}));
    task(&h, "c", json!({"title": "Build", "project": d, "status": "doing"}));
    task(&h, "e", json!({"title": "Shipped", "project": d, "due": T0 - 5.0 * DAY}));
    mv(&h, "e", "done");
    task(&h, "x", json!({"title": "Elsewhere", "project": "Project:other", "due": T0}));
    put(&h, "Milestone:demo:beta", "Milestone", json!({"title": "Beta", "project": d, "due": T0 + 7.0 * DAY}));
    put(&h, "Milestone:demo:nodue", "Milestone", json!({"title": "Someday", "project": d}));
    put(&h, "Milestone:other:m", "Milestone", json!({"title": "Not ours", "project": "Project:other", "due": T0}));
    (h, c)
}

#[test]
fn the_markdown_has_the_board_by_status_and_the_timeline_by_date() {
    let (h, _c) = export_world();
    let md = lines(get(&h, "Project:demo", "markdown"));
    assert_eq!(md[0], "# Demo");
    let at = |s: &str| md.iter().position(|l| l == s).unwrap_or_else(|| panic!("no line {s:?} in {md:?}"));
    assert!(at("## Board") < at("### To do") && at("### To do") < at("### Doing") && at("### Doing") < at("### Blocked") && at("### Blocked") < at("### Done") && at("### Done") < at("## Timeline"));
    let under = |head: &str, next: &str| -> Vec<String> { md[at(head) + 1..at(next)].iter().filter(|l| l.starts_with("- ")).cloned().collect() };
    let todo = under("### To do", "### Doing");
    assert_eq!(todo.len(), 2, "{todo:?}");
    assert!(todo[0].starts_with("- [ ] Late, thing") && todo[0].contains("due 2027-01-13"), "the earlier due first: {todo:?}");
    assert_eq!(todo[1], "- [ ] Write docs (ann, due 2027-01-18, est 5, doc)");
    assert_eq!(under("### Doing", "### Blocked"), vec!["- [ ] Build".to_string()]);
    assert!(under("### Blocked", "### Done").is_empty());
    assert_eq!(under("### Done", "## Timeline"), vec!["- [x] Shipped (due 2027-01-10)".to_string()]);
    let tl: Vec<&String> = md[at("## Timeline") + 1..].iter().filter(|l| l.starts_with("- ")).collect();
    let dates: Vec<&str> = tl.iter().map(|l| &l[2..12]).collect();
    assert_eq!(dates, vec!["2027-01-10", "2027-01-13", "2027-01-18", "2027-01-22"], "{tl:?}");
    assert!(tl[3].contains("milestone") && tl[3].contains("Beta") && tl[2].contains("task") && tl[1].contains("overdue"), "{tl:?}");
    assert!(!md.iter().any(|l| l.contains("Elsewhere") || l.contains("Not ours") || l.contains("Someday")), "only this project's dated things: {md:?}");
}

/// a small reader of the iCalendar text: unfolded lines (CRLF) into components of properties
fn ics(v: J) -> Vec<(String, Vec<(String, String)>)> {
    let s = v.as_str().expect("ics text").to_string();
    assert!(s.ends_with("\r\n") && !s.replace("\r\n", "").contains('\n'), "CRLF line ends");
    let mut out = vec![]; let mut cur: Option<(String, Vec<(String, String)>)> = None; let mut depth = vec![];
    for l in s.split("\r\n").filter(|l| !l.is_empty()) {
        let (k, v) = l.split_once(':').unwrap_or_else(|| panic!("a property line has a colon: {l:?}"));
        match k {
            "BEGIN" => { depth.push(v.to_string()); if v != "VCALENDAR" { cur = Some((v.to_string(), vec![])); } }
            "END" => { assert_eq!(depth.pop().as_deref(), Some(v)); if let Some(c) = cur.take() { out.push(c); } }
            _ => { if let Some(c) = cur.as_mut() { c.1.push((k.to_string(), v.to_string())); } else { assert!(["VERSION", "PRODID"].contains(&k), "{l}"); } }
        }
    }
    assert!(depth.is_empty(), "every BEGIN is closed");
    out
}
fn prop<'a>(c: &'a (String, Vec<(String, String)>), k: &str) -> &'a str { c.1.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str()).unwrap_or_else(|| panic!("{k} in {c:?}")) }

#[test]
fn the_ics_has_a_vevent_per_dated_milestone_and_a_vtodo_per_dated_task_of_the_project() {
    let (h, _c) = export_world();
    let cs = ics(get(&h, "Project:demo", "ics"));
    let events: Vec<_> = cs.iter().filter(|c| c.0 == "VEVENT").collect();
    let todos: Vec<_> = cs.iter().filter(|c| c.0 == "VTODO").collect();
    assert_eq!((events.len(), todos.len()), (1, 3), "{cs:?}");
    assert_eq!((prop(events[0], "DTSTART;VALUE=DATE"), prop(events[0], "SUMMARY"), prop(events[0], "UID")), ("20270122", "Milestone: Beta", "Milestone:demo:beta@babyseat"));
    let by = |uid: &str| todos.iter().find(|c| prop(c, "UID") == uid).unwrap_or_else(|| panic!("{uid} in {todos:?}"));
    let a = by("PmTask:memo:a@babyseat");
    assert_eq!((prop(a, "DUE;VALUE=DATE"), prop(a, "SUMMARY"), prop(a, "STATUS")), ("20270118", "Write docs", "NEEDS-ACTION"));
    assert_eq!(prop(by("PmTask:memo:e@babyseat"), "STATUS"), "COMPLETED");
    assert_eq!(prop(by("PmTask:memo:b@babyseat"), "SUMMARY"), "Late\\, thing\\; with \\\\ chars", "text is escaped: , ; and a backslash");
    for c in cs.iter() {
        let st = prop(c, "DTSTAMP");
        assert_eq!(st, "20270115T080000Z", "the stamp is the time of the latest change (the fake clock), in UTC");
        assert!(st.len() == 16 && st.ends_with('Z') && st.as_bytes()[8] == b'T' && st[..8].bytes().all(|b| b.is_ascii_digit()) && st[9..15].bytes().all(|b| b.is_ascii_digit()), "a UTC stamp: {st}");
    }
}

#[test]
fn the_ics_text_does_not_change_when_only_the_clock_does() {
    let (h, c) = export_world();
    let before = get(&h, "Project:demo", "ics");
    go(&h, &c, T0 + 40.0 * DAY);
    assert_eq!(get(&h, "Project:demo", "ics"), before);
}

#[test]
fn writing_a_path_writes_the_file_entity_of_the_fs_peer_and_clears_the_path() {
    let (h, _c) = export_world();
    h.set_linked("fs", true);
    let sent = |h: &Host| -> Vec<(String, String, J)> { h.take_forwarded(&|ns| ns == "fs").into_iter().map(|(e, p, v, _)| (e, p, v)).collect() };
    w(&h, "Project:demo", "export_md", json!("exports/demo.md"));
    assert_eq!(sent(&h), vec![("fs::File:exports/demo.md".to_string(), "content".to_string(), get(&h, "Project:demo", "markdown"))]);
    assert!(get(&h, "Project:demo", "export_md").is_null(), "the path is consumed");
    w(&h, "Project:demo", "export_ics", json!("exports/demo.ics"));
    assert_eq!(sent(&h), vec![("fs::File:exports/demo.ics".to_string(), "content".to_string(), get(&h, "Project:demo", "ics"))]);
    task(&h, "n", json!({"title": "Brand new", "project": "Project:demo"}));
    w(&h, "Project:demo", "export_md", json!("exports/demo.md"));
    let again = sent(&h);
    assert_eq!(again.len(), 1);
    assert!(again[0].2.as_str().unwrap().contains("Brand new"), "the same path again is a fresh export");
}

// ---- the GitHub sync, on a fake http peer ----
/// what the seat has asked of the http peer since the last call: the props of each request entity, by id
fn asked(h: &Host) -> std::collections::BTreeMap<String, Map<String, J>> {
    let mut m: std::collections::BTreeMap<String, Map<String, J>> = Default::default();
    for (e, p, v, _) in h.take_forwarded(&|ns| ns == "http") {
        let row = m.entry(e).or_default();
        if p.is_empty() { for (k, x) in v["props"].as_object().into_iter().flatten() { if !x.is_null() { row.insert(k.clone(), x.clone()); } } } else { row.insert(p, v); }   // a birth carries its props, a write one
    }
    m
}
/// the peer's answer, as the link feeds it: the entity `http::Fetch:<handle>:<n>` with the response props
fn answer(h: &Host, id: &str, status: u32, body: &str) {
    let ok = status != 0;
    let mut p = props(json!({"finished": true, "status": if ok { "ok" } else { "error" }, "head": if ok { format!("{status} OK") } else { "connection refused".to_string() }, "ms": 5, "started": 1.0}));
    if ok { p.insert("http_status".into(), json!(status)); p.insert("headers".into(), json!({})); p.insert("body".into(), json!(body)); }
    h.feed_val(id, LinkVal::Props(p), 2.0); h.pump();
}
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn gh() -> (Host, Clock) {
    let (h, c) = seat();
    h.set_linked("http", true);
    put(&h, "GithubSync:memo", "GithubSync", json!({"repo": "acme/widgets", "project": "Project:memo", "token_env": "GH_TOKEN"}));
    (h, c)
}
const ISSUES: &str = r#"[
 {"number": 1, "title": "Crash on start", "state": "open", "html_url": "https://github.com/acme/widgets/issues/1", "labels": [{"name": "bug"}, {"name": "p1"}], "assignee": {"login": "ann"}},
 {"number": 2, "title": "Old thing", "state": "closed", "html_url": "https://github.com/acme/widgets/issues/2", "labels": [], "assignee": null},
 {"number": 3, "title": "A pull request", "state": "open", "html_url": "x", "labels": [], "pull_request": {"url": "y"}}
]"#;
const TWO: &str = r#"[{"number": 1, "title": "A", "state": "open", "html_url": "u", "labels": []}, {"number": 2, "title": "B", "state": "open", "html_url": "u", "labels": []}]"#;
const PULL1: &str = "http::Fetch:pm-gh:memo:pull:1";

#[test]
fn a_pull_asks_the_http_peer_for_the_issues_with_the_token_by_name_only() {
    let (h, _c) = gh();
    w(&h, "GithubSync:memo", "pull", json!(1));
    let a = asked(&h);
    let r = a.get(PULL1).unwrap_or_else(|| panic!("no request in {a:?}"));
    assert_eq!(r["url"], json!("https://api.github.com/repos/acme/widgets/issues?state=all&per_page=100&page=1"));
    assert_eq!(r["bearer_env"], json!("GH_TOKEN"), "the NAME of the variable: the peer reads its value from its own environment");
    assert!(r["headers"]["user-agent"].is_string() && r["headers"]["accept"].is_string(), "{r:?}");
    assert!(!serde_json::to_string(r).unwrap().to_lowercase().contains("authorization"), "no token and no Authorization header travel through the seat");
}

#[test]
fn a_tie_that_cannot_be_used_asks_for_nothing_and_says_why() {
    let (h, _c) = gh();
    for (prop, bad, why) in [("repo", json!("widgets"), "owner/name"), ("repo", json!("a b/c"), "owner/name"), ("token_env", json!("my token"), "environment variable"), ("project", json!(""), "project")] {
        let good = get(&h, "GithubSync:memo", prop);
        w(&h, "GithubSync:memo", prop, bad.clone());
        w(&h, "GithubSync:memo", "pull", json!(prop));
        assert!(asked(&h).is_empty(), "{prop}={bad}: no request");
        assert!(get(&h, "GithubSync:memo", "refused").as_str().unwrap_or("").contains(why), "{prop}={bad}: {:?}", get(&h, "GithubSync:memo", "refused"));
        w(&h, "GithubSync:memo", prop, good);
    }
}

#[test]
fn the_issues_become_tasks_pull_requests_are_left_out_and_a_closed_issue_is_done() {
    let (h, _c) = gh();
    w(&h, "GithubSync:memo", "pull", json!(1));
    asked(&h);
    answer(&h, PULL1, 200, ISSUES);
    let t1 = "PmTask:memo:gh-1";
    assert_eq!((get(&h, t1, "title"), get(&h, t1, "state"), get(&h, t1, "owner"), get(&h, t1, "project")), (json!("Crash on start"), json!("todo"), json!("ann"), json!("Project:memo")));
    assert_eq!(get(&h, t1, "labels"), json!(["bug", "p1"]));
    assert_eq!((get(&h, t1, "gh_number"), get(&h, t1, "gh_state"), get(&h, t1, "notes")), (json!(1), json!("open"), json!("https://github.com/acme/widgets/issues/1")));
    assert_eq!(get(&h, "PmTask:memo:gh-2", "state"), json!("done"));
    assert!(get(&h, "PmTask:memo:gh-3", "title").is_null(), "a pull request is not an issue");
    assert_eq!(get(&h, "GithubSync:memo", "pulled"), json!(2));
    assert!(asked(&h).is_empty(), "a status that came from GitHub is not pushed back");
}

#[test]
fn a_second_pull_follows_the_state_and_keeps_what_the_person_edited() {
    let (h, _c) = gh();
    w(&h, "GithubSync:memo", "pull", json!(1)); asked(&h); answer(&h, PULL1, 200, ISSUES);
    w(&h, "PmTask:memo:gh-1", "title", json!("Crash on start (mine)"));
    w(&h, "PmTask:memo:gh-1", "estimate", json!(3));
    w(&h, "GithubSync:memo", "pull", json!(2));
    let a = asked(&h);
    assert!(a.contains_key("http::Fetch:pm-gh:memo:pull:2"), "a new request is a new entity of the peer: {a:?}");
    let next = ISSUES.replacen("\"state\": \"open\"", "\"state\": \"closed\"", 1).replacen("\"state\": \"closed\", \"html_url\": \"https://github.com/acme/widgets/issues/2\"", "\"state\": \"open\", \"html_url\": \"https://github.com/acme/widgets/issues/2\"", 1);
    answer(&h, "http::Fetch:pm-gh:memo:pull:2", 200, &next);
    assert_eq!(get(&h, "PmTask:memo:gh-1", "state"), json!("done"), "closed on GitHub");
    assert_eq!(get(&h, "PmTask:memo:gh-2", "state"), json!("todo"), "reopened on GitHub");
    assert_eq!((get(&h, "PmTask:memo:gh-1", "title"), get(&h, "PmTask:memo:gh-1", "estimate")), (json!("Crash on start (mine)"), json!(3)));
    assert_eq!(get(&h, "Project:memo", "total"), json!(2), "no second copy");
    assert!(asked(&h).is_empty());
}

#[test]
fn a_full_page_asks_for_the_next_one_and_a_short_page_ends_the_pull() {
    let (h, _c) = gh();
    w(&h, "GithubSync:memo", "per_page", json!(2));
    w(&h, "GithubSync:memo", "pull", json!(1));
    let a = asked(&h);
    assert_eq!(a[PULL1]["url"], json!("https://api.github.com/repos/acme/widgets/issues?state=all&per_page=2&page=1"));
    answer(&h, PULL1, 200, TWO);
    let a = asked(&h);
    assert_eq!(a["http::Fetch:pm-gh:memo:pull:2"]["url"], json!("https://api.github.com/repos/acme/widgets/issues?state=all&per_page=2&page=2"));
    answer(&h, "http::Fetch:pm-gh:memo:pull:2", 200, r#"[{"number": 5, "title": "Last", "state": "open", "html_url": "u", "labels": []}]"#);
    assert!(asked(&h).is_empty(), "one issue on a page of two: that was the last");
    assert_eq!(get(&h, "Project:memo", "total"), json!(3));
}

#[test]
fn a_failed_pull_says_so_and_creates_nothing() {
    let (h, _c) = gh();
    w(&h, "GithubSync:memo", "pull", json!(1)); asked(&h);
    answer(&h, PULL1, 0, "");
    assert!(get(&h, "GithubSync:memo", "error").as_str().unwrap_or("").contains("connection refused"), "{:?}", get(&h, "GithubSync:memo", "error"));
    w(&h, "GithubSync:memo", "pull", json!(2)); asked(&h);
    answer(&h, "http::Fetch:pm-gh:memo:pull:2", 403, r#"{"message": "API rate limit exceeded"}"#);
    assert!(get(&h, "GithubSync:memo", "error").as_str().unwrap_or("").contains("403"), "{:?}", get(&h, "GithubSync:memo", "error"));
    assert_eq!(get(&h, "Project:memo", "total"), json!(0));
}

#[test]
fn done_here_closes_the_issue_there_and_the_answer_is_not_pushed_again() {
    let (h, _c) = gh();
    w(&h, "GithubSync:memo", "pull", json!(1)); asked(&h); answer(&h, PULL1, 200, ISSUES);
    mv_k(&h, "memo:gh-1", "doing");
    assert!(asked(&h).is_empty(), "doing is still open on GitHub");
    mv_k(&h, "memo:gh-1", "done");
    let a = asked(&h);
    let (id, r) = a.iter().next().unwrap_or_else(|| panic!("no push")).clone();
    assert_eq!(id, "http::Fetch:pm-gh:push:PmTask:memo:gh-1:1");
    assert_eq!((r["method"].clone(), r["url"].clone(), r["bearer_env"].clone()), (json!("PATCH"), json!("https://api.github.com/repos/acme/widgets/issues/1"), json!("GH_TOKEN")));
    assert_eq!(serde_json::from_str::<J>(r["body"].as_str().unwrap()).unwrap(), json!({"state": "closed"}));
    answer(&h, id, 200, r#"{"number": 1, "state": "closed"}"#);
    assert_eq!(get(&h, "PmTask:memo:gh-1", "gh_state"), json!("closed"));
    assert!(asked(&h).is_empty());
    mv_k(&h, "memo:gh-1", "todo");
    let a = asked(&h);
    let r = a.values().find(|r| r.contains_key("method")).expect("the reopen is pushed (the old request entity is deleted: that is no request)");
    assert_eq!(serde_json::from_str::<J>(r["body"].as_str().unwrap()).unwrap(), json!({"state": "open"}));
}

#[test]
fn a_failed_push_is_on_the_task_and_a_task_with_no_issue_pushes_nothing() {
    let (h, _c) = gh();
    task(&h, "plain", json!({"project": "Project:memo"}));
    mv_k(&h, "memo:plain", "done");
    assert!(asked(&h).is_empty(), "a task that is no issue pushes nothing");
    w(&h, "GithubSync:memo", "pull", json!(1)); asked(&h); answer(&h, PULL1, 200, ISSUES);
    mv_k(&h, "memo:gh-1", "done");
    let id = asked(&h).keys().next().unwrap().clone();
    answer(&h, &id, 401, r#"{"message": "Bad credentials"}"#);
    assert!(get(&h, "PmTask:memo:gh-1", "gh_error").as_str().unwrap_or("").contains("401"), "{:?}", get(&h, "PmTask:memo:gh-1", "gh_error"));
    assert_eq!(get(&h, "PmTask:memo:gh-1", "gh_state"), json!("open"), "GitHub did not take it");
}
fn mv_k(h: &Host, key: &str, to: &str) { w(h, &format!("PmTask:{key}"), "to", json!(to)); }

// ---- the standup digest ----
const MIDNIGHT: f64 = 1_799_971_200.0;      // 2027-01-15 00:00 UTC; T0 is 08:00 of that day
fn chat_texts(h: &Host) -> Vec<String> {
    let members: Vec<String> = serde_json::from_value(get(h, "membrane::Chat:main", "members")).unwrap_or_default();
    members.iter().map(|m| get(h, m, "text").as_str().unwrap_or("").to_string()).collect()
}
fn fire(h: &Host, c: &Clock, at: f64) { go(h, c, at); h.write("Cron:pm-standup", "fired", json!({"id": format!("f{at}"), "at": at}), "person"); h.pump(); }
fn standup_world() -> (Host, Clock) {
    let (h, c) = seat();
    put(&h, "Project:memo", "Project", json!({"status": "active"}));
    put(&h, "Project:old", "Project", json!({"status": "paused"}));
    task(&h, "a", json!({"title": "Write docs", "project": "Project:memo"}));
    task(&h, "b", json!({"title": "Shipped", "project": "Project:memo"}));
    task(&h, "c", json!({"title": "Build", "project": "Project:memo"}));
    task(&h, "d", json!({"title": "Waits", "project": "Project:memo", "reason": "waiting for the vendor"}));
    task(&h, "e", json!({"title": "Two days ago", "project": "Project:memo"}));
    task(&h, "p", json!({"title": "Paused project", "project": "Project:old"}));
    go(&h, &c, MIDNIGHT - 10.0 * 3600.0); mv(&h, "a", "done");
    go(&h, &c, MIDNIGHT - 20.0 * 3600.0); mv(&h, "b", "done");
    go(&h, &c, MIDNIGHT - 30.0 * 3600.0); mv(&h, "e", "done");
    go(&h, &c, MIDNIGHT - 5.0 * 3600.0); mv(&h, "p", "done");
    mv(&h, "c", "doing"); mv(&h, "d", "blocked");
    task(&h, "q", json!({"title": "Paused doing", "project": "Project:old"})); mv(&h, "q", "doing");
    go(&h, &c, T0);
    (h, c)
}

#[test]
fn the_start_makes_the_cron_for_nine_every_day_and_leaves_one_that_is_there() {
    let (h, _c) = seat();
    assert_eq!(get(&h, "Cron:pm-standup", "schedule"), json!("0 9 * * *"));
    assert!(get(&h, "Cron:pm-standup", "problem").is_null());
    assert_eq!(get(&h, "Cron:pm-standup", "next").as_f64(), Some(MIDNIGHT + 9.0 * 3600.0), "armed for the next 09:00");
    w(&h, "Cron:pm-standup", "schedule", json!("30 8 * * 1-5"));
    boot(&h);
    assert_eq!(get(&h, "Cron:pm-standup", "schedule"), json!("30 8 * * 1-5"), "the owner's schedule stays");
}

#[test]
fn the_fire_says_yesterdays_done_todays_doing_and_the_blocked_of_the_active_projects_in_the_chat() {
    let (h, c) = standup_world();
    fire(&h, &c, MIDNIGHT + 9.0 * 3600.0);
    let said = chat_texts(&h);
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0], "Standup 2027-01-15\nDone yesterday (2): Shipped; Write docs\nDoing today (1): Build\nBlocked (1): Waits - waiting for the vendor");
    assert_eq!(get(&h, &format!("membrane::Chat:main:message:{}", {
        let m: Vec<String> = serde_json::from_value(get(&h, "membrane::Chat:main", "members")).unwrap(); m[0].rsplit(':').next().unwrap().to_string() }), "sent_by"), json!("pm"));
}

#[test]
fn a_section_with_nothing_is_left_out_and_a_day_with_nothing_says_nothing() {
    let (h, c) = standup_world();
    mv(&h, "c", "todo"); mv(&h, "d", "todo");
    fire(&h, &c, MIDNIGHT + 9.0 * 3600.0);
    assert_eq!(chat_texts(&h), vec!["Standup 2027-01-15\nDone yesterday (2): Shipped; Write docs".to_string()]);
    fire(&h, &c, MIDNIGHT + 9.0 * 3600.0 + 3.0 * DAY);
    assert_eq!(chat_texts(&h).len(), 1, "three days on nothing was done the day before, nothing is doing: no message");
}

#[test]
fn each_fire_is_its_own_message() {
    let (h, c) = standup_world();
    fire(&h, &c, MIDNIGHT + 9.0 * 3600.0);
    fire(&h, &c, MIDNIGHT + 9.0 * 3600.0 + DAY);
    let said = chat_texts(&h);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[1].starts_with("Standup 2027-01-16\nDoing today (1): Build"), "the next day: yesterday's done is gone: {said:?}");
}

// ---- the app on the whole barest seat (the app above barest.c1f, as `cliffvm run <packs> barest.c1f pm.c1f` loads it) ----
fn whole() -> (Host, String, String) {
    zone();
    cliffvm::expr::set_eval_time_ms(Some(10_000));
    let mut o = Options::new(None);
    o.effects = false;
    let h = Host::open(o).unwrap();
    let r = repo();
    for (i, n) in common::seat_packs(&r, &["cron", "fs", "fetch"], &[]).iter().enumerate() { h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), i == 0).unwrap_or_else(|e| panic!("{n}: {e}")); }
    let (barest, pm) = (r.join("membrane/apps/barest.c1f"), r.join("membrane/apps/pm.c1f"));
    let l = h.load_app(&barest, false).unwrap();
    assert!(l.msgs.is_empty(), "barest loads clean: {:?}", l.msgs);
    let l = h.load_app(&pm, false).unwrap();
    assert!(l.msgs.is_empty(), "the pm app loads clean on the whole seat: {:?}", l.msgs);
    h.rebuild();
    let (b, p) = (barest.to_string_lossy().to_string(), pm.to_string_lossy().to_string());
    // the folders of the apps, the upper layer first (docs/c1f-layers.md)
    cliffvm::host::boot_started(&h, &props(json!({"app_dirs": [p.clone(), b.clone()], "chat_claude_bin": "/usr/bin/true", "seat_default": "claude", "chat_auth": "login"})), true);
    h.pump();
    (h, b, p)
}

#[test]
fn the_app_loads_on_the_whole_seat_and_the_barest_help_still_reads_its_own_folder() {
    let (h, barest, _pm) = whole();
    assert_eq!(get(&h, "Boot:seat", "help_dir"), json!(barest), "with a layer above the barest app the help folder is still the barest app's");
    assert_eq!(get(&h, "Help:start", "file"), json!(format!("{barest}/help/start.md")));
    assert_eq!(get(&h, "Project:memo", "state"), json!("active"), "the app's start ran with the seat's");
}

#[test]
fn the_app_has_a_help_topic_for_memo_that_is_a_file_of_its_own_folder() {
    let (h, _barest, pm) = whole();
    assert_eq!(get(&h, "Help:pm", "file"), json!(format!("{pm}/help/pm.md")));
    let text = std::fs::read_to_string(format!("{pm}/help/pm.md")).expect("the help file is there");
    for name in ["Project", "PmTask", "Milestone", "Sprint", "GithubSync", "export_md", "export_ics", "Cron:pm-standup", "to", "next_task", "burndown"] { assert!(text.contains(name), "the help names {name}"); }
    assert!(!text.contains("```c1f") && !text.contains("```cliff"), "no code block in this help: a block of the barest help is a test (help_1143.rs), and this help's examples are writes in a table");
}

#[test]
fn memos_model_reaches_the_app_with_the_entity_writes_it_has() {
    let (h, _b, _p) = whole();
    // what `entity_write` does: a write makes the entity (its class from its id) and a setter reacts
    put(&h, "PmTask:memo:x", "PmTask", json!({"title": "X", "project": "Project:memo"}));
    w(&h, "PmTask:memo:x", "to", json!("doing"));
    assert_eq!(get(&h, "PmTask:memo:x", "state"), json!("doing"));
    assert_eq!(get(&h, "Project:memo", "next_task"), J::Null);
    let d = get(&h, "PmBoard:main", "data");
    assert!(d["tasks"].as_array().unwrap().iter().any(|t| t["id"] == json!("PmTask:memo:x") && t["state"] == json!("doing")), "{d}");
}

//! The help teaches the model to keep a fact it verified (#1143): nothing hands it the machine's facts (no pack reads them for it, the banner does not state them).
//! `Help:staged` says: a command that answered a question is kept as ONE `Memory:` note (question, argv, the answer copied from the Process's `output`, when), because the peer's Process keeps its output only while it lives; and a closed question is looked up in the notes before a program runs again.
use std::path::PathBuf;
fn repo() -> PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn text(f: &str) -> String { std::fs::read_to_string(repo().join(f)).unwrap_or_else(|e| panic!("{f}: {e}")) }

#[test]
fn the_help_teaches_a_verified_fact_is_kept_as_a_note_copied_from_output() {
    let t = text("membrane/apps/barest.c1f/help/staged.md");
    let i = t.find("A fact you verified").expect("Help:staged has the passage `A fact you verified`");
    let p = &t[i..];
    let p = &p[..p.find("\n## ").unwrap_or(p.len())];
    for w in ["`output`", "`rc`", "`finished`", "`argv`", "Memory:", "closed", "copy"] { assert!(p.contains(w), "the passage names {w}: {p}"); }
    assert!(!p.contains("stdout"), "the peer publishes `output`, never `stdout`: {p}");
    assert!(p.contains("notes") && (p.contains("`think`") || p.contains("`examine`")), "a closed question is looked up in the notes first: {p}");
}

#[test]
fn nothing_hands_the_model_the_machine() {
    let r = repo();
    assert!(!r.join("membrane/packs/machine.c1f").exists(), "no pack writes the machine's facts for the model");
    let b = text("membrane/apps/barest.c1f/default_banner.c1f");
    assert!(!b.contains("Machine:self") && !b.contains("This machine"), "the banner states no machine fact");
    assert!(!text("membrane/apps/barest.c1f/help/start.md").contains("Machine:self"), "Help:start names no Machine:self");
}

//! `Pack.defs` (door_tools.c1f): a pack written from a LIST of definition lines instead of one quoted blob. The setter joins them with real
//! newlines into the pack's `text` (which the host then loads), so the model never embeds newlines or escapes a whole pack -- the exact slips
//! that kept its memory packs in `error`. This checks the c1f mechanism on a plain class (`Sheet.text = join(this.defs, '\n')`, the line
//! door_tools ships); the pack load on a `Pack:<name>` text write is the host's own (docs/field-as-derivation.md).
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn open() -> Host { let mut o = Options::new(None); o.effects = false; Host::open(o).unwrap() }
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }

#[test]
fn defs_joins_definition_lines_into_text_with_real_newlines() {
    let h = open();
    h.load_pack("dtest", "PACK dtest 1\nSheet.shown getter: this.eid\nSheet.defs on-setter join-defs:\n  ALWAYS:\n    this.text = join(this.defs, '\\n')\n")
        .unwrap_or_else(|e| panic!("{e}"));
    h.born("Sheet:a", "Sheet", props(json!({})), "person");
    h.rebuild();
    h.write("Sheet:a", "defs", json!(["P.name getter: 'Ann'", "P.age getter: 41"]), "person");
    assert_eq!(h.get("Sheet:a", "text"), json!("P.name getter: 'Ann'\nP.age getter: 41"), "the definition lines are joined with real newlines");
}

#[test]
fn defs_rewrites_the_text_on_each_write() {
    let h = open();
    h.load_pack("dtest2", "PACK dtest2 1\nCard.shown getter: this.eid\nCard.defs on-setter join-defs:\n  ALWAYS:\n    this.text = join(this.defs, '\\n')\n")
        .unwrap_or_else(|e| panic!("{e}"));
    h.born("Card:c", "Card", props(json!({})), "person");
    h.rebuild();
    h.write("Card:c", "defs", json!(["A.x getter: 1"]), "person");
    assert_eq!(h.get("Card:c", "text"), json!("A.x getter: 1"), "one line, no trailing newline");
    h.write("Card:c", "defs", json!(["A.x getter: 2", "A.y getter: 3"]), "person");
    assert_eq!(h.get("Card:c", "text"), json!("A.x getter: 2\nA.y getter: 3"), "a rewrite replaces the whole text");
}

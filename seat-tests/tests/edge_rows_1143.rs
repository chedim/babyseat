//! `edge_rows` OF A COMMON ENTITY IS LINEAR IN ITS MENTIONS, AND THE SAME ROWS (#1143, Memo 2026-11-29: `Word:lemma:the` has 3,647 mentions and ONE compute of its `edge_rows` took 3.2 s, 11% of all getter time of a boot,
//! 0.9 ms a row). The getter read `len(this.mentioned_in)` inside its comprehension: every element read the whole list again (a copy of it), so a compute was quadratic. The reference is the old expression, kept here as
//! `edge_rows_old` on the three entity classes: the rows must be equal, text for text, and the new getter much faster on a long list.
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};
use std::path::PathBuf;

fn repo() -> PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }

const OLD: &str = "PACK edgeold 1\nIMPORT mentions 1\n\
Word.edge_rows_old getter: join([str({'key': e['text'] + '#' + str(e['sentence']), 'text': e['text'], 'sent': e['sentence'], 'w': 1 / len(this.mentioned_in)}) for e in this.mentioned_in], ',') if this.mentioned_in else ''\n\
Identifier.edge_rows_old getter: join([str({'key': e['text'] + '#' + str(e['sentence']), 'text': e['text'], 'sent': e['sentence'], 'w': 1 / len(this.mentioned_in)}) for e in this.mentioned_in], ',') if this.mentioned_in else ''\n\
Path.edge_rows_old getter: join([str({'key': e['text'] + '#' + str(e['sentence']), 'text': e['text'], 'sent': e['sentence'], 'w': 1 / len(this.mentioned_in)}) for e in this.mentioned_in], ',') if this.mentioned_in else ''\n";

fn host() -> Host {
    cliffvm::expr::set_eval_time_ms(Some(60_000));
    let mut o = Options::new(None);
    o.effects = false;
    let h = Host::open(o).unwrap();
    let r = repo();
    for n in ["fetch", "semtext", "mentions"] { h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), n == "fetch").unwrap_or_else(|e| panic!("{n}: {e}")); }
    h.load_pack("edgeold", OLD).unwrap();
    h.rebuild();
    h
}
fn mentions(n: usize) -> J { J::Array((0..n).map(|i| json!({"text": format!("membrane::Chat:main:message:m{i:05}:body"), "sentence": i % 7})).collect()) }

#[test]
fn the_rows_are_the_same_as_the_old_getters_for_every_entity_class_and_for_an_empty_list() {
    let h = host();
    for (eid, cls, n) in [("Word:lemma:item", "Word", 5usize), ("Identifier:name:my_fn", "Identifier", 3), ("Path:path:/a/b", "Path", 2), ("Word:lemma:rare", "Word", 1), ("Word:lemma:none", "Word", 0)] {
        h.born(eid, cls, props(json!({"mentioned_in": mentions(n)})), "person");
        h.pump();
        let (new, old) = (h.get(eid, "edge_rows"), h.get(eid, "edge_rows_old"));
        assert_eq!(new, old, "{eid} ({n} mentions): the rows are the same text");
        if n > 0 { assert!(new.as_str().unwrap_or("").contains("\"w\":") || new.as_str().unwrap_or("").contains("'w'"), "{eid}: the rows hold the weight: {new}"); }
    }
}

#[test]
fn a_long_list_costs_the_new_getter_a_small_fraction_of_the_old_ones_time() {
    let h = host();
    cliffvm::stats::set_on(true);
    cliffvm::stats::global_clear();
    h.born("Word:lemma:hub", "Word", props(json!({"mentioned_in": mentions(1500)})), "person");
    h.pump();
    let rows = cliffvm::stats::global_lifetime();
    cliffvm::stats::set_on(false);
    let ms = |p: &str| rows.iter().filter(|r| r.cls == "Word" && r.prop == p && r.kind == "getter").map(|r| r.ns as f64 / 1e6).sum::<f64>();
    let (new, old) = (ms("edge_rows"), ms("edge_rows_old"));
    eprintln!("EDGE_ROWS 1500 mentions: new {new:.1} ms, old {old:.1} ms");
    assert!(old > 50.0, "the old expression is slow on 1,500 mentions ({old:.1} ms): the test measures something");
    assert!(new * 5.0 < old, "the new getter takes {new:.1} ms against the old one's {old:.1} ms: at least five times faster");
    assert_eq!(h.get("Word:lemma:hub", "edge_rows"), h.get("Word:lemma:hub", "edge_rows_old"), "and the same rows");
}

//! `field_rows` DOES NOT SCAN THE MENTIONS OF A DUST WORD (#1143, Memo 2026-11-29: the second-largest getter of a boot, `SemText.field_rows`, 7.1 s in 1,035 computes). It walked the whole `mentioned_in` of EVERY entity of a text (`the`
//! has 3,647 entries) to find the text's own sentences, and only then dropped the words shorter than `field_word_min`. Dropping them first gives the same rows without the scan. The reference is the old expression, kept
//! here as `field_rows_old`.
use cliffvm::host::{boot_started, Host, Options};
use serde_json::{json, Map, Value as J};
use std::path::PathBuf;

fn repo() -> PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }

const MAKER: &str = "PACK frmaker 1\nIMPORT semtext 1\nIMPORT mentions 1\nIMPORT chat 1\n\
Box.say on-setter say:\n  WHEN this.say != None:\n    membrane::Chat:main:message[${this.say}['id']]:body = SemText(text: ${this.say}['text'])\n    membrane::Chat:main:message[${this.say}['id']]:body.mention = True\n";
// the landing is held open so both getters can be computed at any time: the three getters that say WHAT landed are constants
const OPEN: &str = "PACK fropen 1\nIMPORT semtext 1\nIMPORT field 1\nSemText.field_land getter: [0]\nSemText.field_from getter: 0\nSemText.field_upto getter: 1000\n";
// the expression as it was
const OLD: &str = "PACK frold 1\nIMPORT semtext 1\nIMPORT field 1\n\
SemText.field_rows_old getter:\n  WHEN this.field_land == None: None\n  ELSE:\n    rows = [{'e': str(m), 'w': startswith(str(m), 'Word:'), 't': str(${m}['lemma'] or ${m}['name'] or ${m}['path']), 'L': [x['sentence'] for x in (${m}['mentioned_in'] or []) if x['text'] == this.eid and x['sentence'] >= this.field_from and x['sentence'] < this.field_upto]} for m in this.mentions]\n    [r for r in rows if len(r['L']) > 0 and not (r['w'] and len(r['t']) < this.field_word_min)]\n";

fn seat() -> Host {
    cliffvm::expr::set_eval_time_ms(Some(60_000));
    let mut o = Options::new(None);
    o.effects = false;
    let h = Host::open(o).unwrap();
    let r = repo();
    let list = std::fs::read_to_string(r.join("membrane/apps/barest.packs")).unwrap();
    for (i, n) in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).enumerate() {
        h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), i == 0).unwrap_or_else(|e| panic!("{n}: {e}"));
    }
    h.load_app(&r.join("membrane/packs/launcher.c1f"), false).unwrap();
    h.load_app(&r.join("membrane/apps/barest.c1f"), false).unwrap();
    h.load_pack("frmaker", MAKER).unwrap();
    h.load_pack("fropen", OPEN).unwrap();
    h.load_pack("frold", OLD).unwrap();
    h.rebuild();
    let mut f = Map::new();
    f.insert("seat_backend".into(), json!("http://127.0.0.1:9"));
    f.insert("embed_model".into(), json!("m"));
    boot_started(&h, &f, true);
    h.pump();
    h.born("Box:a", "Box", Map::new(), "person");
    h.pump();
    h
}
const Q: &str = "membrane::Embed:queue";
fn hashed(t: &str) -> Vec<f64> {
    let mut x: u64 = 0xcbf29ce484222325;
    for b in t.bytes() { x ^= b as u64; x = x.wrapping_mul(0x100000001b3); }
    (0..16u32).map(|i| { let y = x.rotate_left(i * 4) ^ (i as u64).wrapping_mul(0x9e3779b97f4a7c15); ((y % 2000) as f64) / 1000.0 - 1.0 }).collect()
}
fn drain(h: &Host) {
    for _ in 0..80 {
        let j = h.get(Q, "inflight");
        if j.is_null() || h.get(Q, "flying") != json!(true) { break; }
        let ins: Vec<String> = j["unc"].as_array().unwrap().iter().map(|x| x["text"].as_str().unwrap().to_string()).collect();
        if ins.is_empty() { break; }
        let embeddings: Vec<Vec<f64>> = ins.iter().map(|t| hashed(t)).collect();
        h.write("Fetch:embed", "request_result", json!({"id": j["id"], "status": "ok", "rc": 0, "head": "HTTP/1.1 200 OK", "http_status": 200, "headers": {}, "body": json!({"model": "m", "embeddings": embeddings}).to_string()}), "driver:request");
        h.pump();
    }
}

/// `n` texts that all say the dust words (fewer than four letters: `it is of use to us all to see it`), each with an identifier of its own and a few shared
fn field(n: usize) -> Host {
    let h = seat();
    for i in 0..n {
        h.write("Box:a", "say", json!({"id": format!("m{i:04}"), "text": format!("It is of use to us all to see it with id{}_x and sh{}_x.", i, i % 7)}), "person");
        h.pump();
    }
    h
}
const E: &str = "membrane::Chat:main:message:m0010:body";

#[test]
fn the_rows_are_the_same_as_the_old_expression_and_leave_out_the_dust_words() {
    let h = field(30);
    let (new, old) = (h.get(E, "field_rows"), h.get(E, "field_rows_old"));
    assert!(new.as_array().map_or(false, |a| !a.is_empty()), "the text has entities that landed: {new}");
    assert_eq!(new, old, "the rows are the same");
    let es: Vec<String> = new.as_array().unwrap().iter().map(|r| r["e"].as_str().unwrap_or("").to_string()).collect();
    assert!(!es.iter().any(|e| ["Word:lemma:is", "Word:lemma:of", "Word:lemma:to"].contains(&e.as_str())), "no dust word is a row: {es:?}");
}

#[test]
fn a_text_with_dust_words_that_every_text_says_costs_a_fraction_of_the_old_expression() {
    let h = field(150);
    // the same recompute of both getters on the same text, by the engine's own accounting
    cliffvm::stats::set_on(true);
    cliffvm::stats::global_clear();
    for k in 0..5 { h.write("Box:a", "say", json!({"id": format!("x{k}"), "text": "It is of use to us all to see it with id1_x."}), "person"); h.pump(); }
    let _ = (h.get(E, "field_rows"), h.get(E, "field_rows_old"));
    let rows = cliffvm::stats::global_lifetime();
    cliffvm::stats::set_on(false);
    let ms = |p: &str| rows.iter().filter(|r| r.cls == "SemText" && r.prop == p && r.kind == "getter").map(|r| r.ns as f64 / 1e6).sum::<f64>();
    let (new, old) = (ms("field_rows"), ms("field_rows_old"));
    eprintln!("FIELD_ROWS 150 texts: new {new:.1} ms, old {old:.1} ms");
    assert!(old > 1.0, "the old expression takes real time on 150 texts ({old:.1} ms): the test measures something");
    assert!(new * 3.0 < old, "the new getter takes {new:.1} ms against the old one's {old:.1} ms: at least three times faster");
    assert_eq!(h.get(E, "field_rows"), h.get(E, "field_rows_old"), "the same rows");
}

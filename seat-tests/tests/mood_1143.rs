//! MOOD (#1143, operator 2026-12-16: "calculate it from the graph/semfield"; membrane/packs/mood.c1f): Memo's mood is where the vectors of its recent chat sentences sit in the field
//! (centred on the background `FieldBg:all`) against the vectors of a few mood phrases (`FieldSeed:Mood:<word>`, made through the embed queue like any term's seed). The closeness to
//! each word is a blend (negative closeness counts nothing); the page's dials are the blend of the words' presets. Memo may override the words, phrases and presets (getters on `Mood`).
//! There is NEVER a real model server here: the test plays the embedding model.
mod common;

use cliffvm::host::{boot_started, Host, Options};
use serde_json::{json, Map, Value as J};
use std::path::PathBuf;

fn repo() -> PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }

/// scratch pack: `Box.say` makes a chat body with the text, mentions it and asks for its vectors (what the chat does); `Probe` reads numbers back
const MAKER: &str = "PACK fieldmaker 1\nIMPORT semtext 1\nIMPORT mentions 1\nIMPORT chat 1\nIMPORT vector 1\n\
Probe.err getter: str(why(${'Mood:main'}['rows']))\n\
Probe.dn getter: distance(${'Mood:main'}['now'], [x * 1.0 for x in ${'Mood:main'}['bgv']])\n\
Probe.ds getter: [distance(${'FieldSeed:Mood:' + w}['v'], [x * 1.0 for x in ${'Mood:main'}['bgv']]) for w in ${'Mood:main'}['words']]\n\
Probe.back getter: [${e}['v'] for e in this.eids]\n\
Probe.near getter: near(this.q, 'Vector', 50)\n\
Box.say on-setter say:\n  WHEN this.say != None:\n    membrane::Chat:main:message[${this.say}['id']]:body = SemText(text: ${this.say}['text'])\n    membrane::Chat:main:message[${this.say}['id']]:body.mention = True\n\
Box.ask on-setter ask:\n  WHEN this.ask != None:\n    membrane::Chat:main:message[this.ask]:body.embed = True\n";

fn load(h: &Host, layer: Option<&str>) {
    let r = repo();
    let list = std::fs::read_to_string(r.join("membrane/apps/barest.packs")).unwrap();
    let names: Vec<String> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect();
    for (i, n) in names.iter().enumerate() {
        let l = h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), i == 0).unwrap_or_else(|e| panic!("{n}: {e}"));
        assert!((n != "field" && n != "mood") || l.msgs.is_empty(), "the {n} pack loads: {:?}", l.msgs);
    }
    h.load_app(&r.join("membrane/packs/launcher.c1f"), false).unwrap();
    h.load_app(&r.join("membrane/apps/barest.c1f"), false).unwrap();
    h.load_pack("fieldmaker", MAKER).unwrap();
    let _ = layer;
    h.rebuild();
}
fn open(file: Option<&str>) -> Host {
    cliffvm::expr::set_eval_time_ms(Some(10_000));
    let mut o = Options::new(file.map(String::from));
    o.effects = false;
    Host::open(o).unwrap()
}
fn start(h: &Host) {
    let mut f = Map::new();
    f.insert("seat_backend".into(), json!("http://127.0.0.1:9"));
    boot_started(h, &f, true);
    h.pump();
}
fn seat_at(file: Option<&str>, layer: Option<&str>) -> Host { let h = open(file); load(&h, layer); start(&h); h.born("Box:a", "Box", props(json!({})), "person"); h.pump(); h }
fn seat() -> Host { seat_at(None, None) }
const Q: &str = "membrane::Embed:queue";
fn body(id: &str) -> String { format!("membrane::Chat:main:message:{id}:body") }

/// the texts of the request now out (none: empty)
fn inputs(h: &Host) -> Vec<String> {
    let j = h.get(Q, "inflight");
    if j.is_null() || h.get(Q, "flying") != json!(true) { return vec![]; }
    j["unc"].as_array().unwrap().iter().map(|x| x["text"].as_str().unwrap().to_string()).collect()
}
/// answer every request until the queue is idle; `f` is the model: a text's vector
fn drain(h: &Host, f: &dyn Fn(&str) -> Vec<f64>) -> Vec<Vec<String>> {
    let mut seen = vec![];
    for _ in 0..50 {
        let ins = inputs(h);
        if ins.is_empty() { break; }
        let id = h.get(Q, "inflight")["id"].clone();
        let embeddings: Vec<Vec<f64>> = ins.iter().map(|t| f(t)).collect();
        h.write("Fetch:embed", "request_result", json!({"id": id, "status": "ok", "rc": 0, "head": "HTTP/1.1 200 OK", "http_status": 200, "headers": {}, "body": json!({"model": "m", "embeddings": embeddings}).to_string()}), "driver:request");
        h.pump();
        seen.push(ins);
    }
    seen
}
fn say(h: &Host, id: &str, text: &str) {
    h.write("Box:a", "say", json!({"id": id, "text": text}), "person");
    h.pump();
    h.write("Box:a", "ask", json!(id), "person");
    h.pump();
}
fn back(h: &Host, eids: &[&str]) -> Vec<J> {
    let n = h.snapshot().keys().filter(|k| k.starts_with("Probe:")).count();
    let p = format!("Probe:p{n}");
    h.born(&p, "Probe", props(json!({"eids": eids})), "person");
    h.pump();
    h.get(&p, "back").as_array().unwrap().clone()
}
fn nums(v: &J) -> Vec<f64> { v.as_array().unwrap_or_else(|| panic!("not a list: {v}")).iter().map(|x| x.as_f64().unwrap()).collect() }

const WORDS: [&str; 5] = ["calm", "focused", "stuck", "curious", "playful"];
fn basis(i: usize) -> Vec<f64> { let mut v = vec![0.0; 8]; v[i] = 1.0; v }
/// set the seed of each word to its own axis, the background to zero-ish, and a recent vector per (name, vector)
fn setup(h: &Host, recent: &[(&str, Vec<f64>)]) {
    for (i, w) in WORDS.iter().enumerate() { h.born(&format!("FieldSeed:Mood:{w}"), "FieldSeed", props(json!({"v": basis(i)})), "driver"); }
    for (n, v) in recent { h.born(&format!("Vector:{n}"), "Vector", props(json!({"of": format!("SemText:{n}"), "start": 0, "v": v})), "driver"); }
    h.write("Mood:main", "recent", json!(recent.iter().map(|(n, _)| format!("Vector:{n}")).collect::<Vec<_>>()), "driver");
    h.pump();
}
fn weights(h: &Host) -> Vec<f64> { nums(&h.get("Mood:main", "weights")) }

#[test]
fn with_nothing_recent_the_mood_is_neutral_and_the_dials_are_the_neutral_ones() {
    let h = seat();
    assert_eq!(h.get("Mood:main", "word"), json!("neutral"));
    let d = h.get("Mood:main", "dials");
    assert_eq!(d, h.get("Mood:main", "neutral"), "no mood, the neutral dials: {d}");
    assert_eq!(h.get("Mood:main", "line"), json!("no mood yet"));
}

#[test]
fn recent_sentences_near_a_word_make_that_the_mood_and_its_preset_the_dials() {
    let h = seat();
    setup(&h, &[("a", basis(2)), ("b", basis(2))]);   // axis 2 = "stuck"
    assert_eq!(h.get("Mood:main", "word"), json!("stuck"));
    let w = weights(&h);
    assert!((w[2] - 1.0).abs() < 1e-6 && w.iter().sum::<f64>() > 0.999, "all of the weight on stuck: {w:?}");
    let p = h.get("Mood:main", "presets")["stuck"].clone();
    for k in ["bright", "pace", "wires", "tint", "r", "g", "b"] { assert!((h.get("Mood:main", "dials")[k].as_f64().unwrap() - p[k].as_f64().unwrap()).abs() < 1e-6, "{k}"); }
}

#[test]
fn two_equally_near_words_blend_their_presets_half_and_half() {
    let h = seat();
    setup(&h, &[("a", basis(0)), ("b", basis(1))]);   // calm + focused
    let w = weights(&h);
    assert!((w[0] - 0.5).abs() < 1e-6 && (w[1] - 0.5).abs() < 1e-6, "{w:?}");
    let ps = h.get("Mood:main", "presets");
    let want = (ps["calm"]["bright"].as_f64().unwrap() + ps["focused"]["bright"].as_f64().unwrap()) / 2.0;
    assert!((h.get("Mood:main", "dials")["bright"].as_f64().unwrap() - want).abs() < 1e-6);
    assert_eq!(h.get("Mood:main", "line"), json!(format!("{}", h.get("Mood:main", "word").as_str().unwrap())), "the line is the top word");
}

#[test]
fn a_word_the_recent_sentences_point_away_from_counts_for_nothing() {
    let h = seat();
    let mut v = basis(1); v[0] = -1.0;   // against calm, toward focused
    setup(&h, &[("a", v)]);
    let w = weights(&h);
    assert_eq!(w[0], 0.0, "calm: negative closeness is no weight: {w:?}");
    assert!(w[1] > 0.0);
}

#[test]
fn the_background_is_taken_out_so_what_every_sentence_shares_does_not_decide() {
    let h = seat();
    let mut bg = vec![0.0; 8]; bg[0] = 0.9;   // everything leans on axis 0 (calm)
    h.born("FieldBg:all", "FieldBg", props(json!({"v": bg, "n": 100})), "driver");
    let mut v = basis(0); v[2] = 0.3;          // the recent text: mostly the shared lean, a little toward stuck (uncentred it would read as calm)
    setup(&h, &[("a", v)]);
    assert_eq!(h.get("Mood:main", "word"), json!("stuck"), "centred, the shared lean on calm is gone");
}

#[test]
fn a_chat_sentence_that_gets_its_vector_is_remembered_newest_first_and_the_window_holds() {
    let h = seat();
    let f = |t: &str| basis((t.len() % 5) + 0);
    for i in 0..14 { say(&h, &format!("{i:03}"), &format!("message number {i}")); drain(&h, &f); }
    let r: Vec<String> = h.get("Mood:main", "recent").as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
    assert_eq!(r.len(), 12, "the window: {r:?}");
    assert!(r[0].contains("013"), "newest first: {r:?}");
    assert!(r.iter().all(|x| x.starts_with("Vector:of:")), "{r:?}");
}

#[test]
fn the_mood_phrases_are_embedded_once_into_seeds_and_are_not_remembered_as_recent() {
    let h = seat();
    let f = |t: &str| basis(if t.contains("quiet") { 0 } else { 3 });
    let seen = drain(&h, &f);
    let asked: Vec<String> = seen.into_iter().flatten().collect();
    let ids: Vec<String> = WORDS.iter().map(|w| format!("FieldSeed:Mood:{w}")).collect();
    for (w, v) in WORDS.iter().zip(back(&h, &ids.iter().map(String::as_str).collect::<Vec<_>>())) { assert!(v.is_array(), "the seed of {w}"); }
    let n = h.get("Mood:main", "words").as_array().unwrap().len();
    assert_eq!(asked.len(), n, "one phrase per word: {asked:?}");
    assert!(h.get("Mood:main", "recent").as_array().map_or(true, |a| a.is_empty()), "a seed is not a sentence of the chat");
    boot_started(&h, &Map::new(), true); h.pump();
    assert!(drain(&h, &f).is_empty(), "a word that has its seed is not asked again");
}

#[test]
fn the_mood_has_a_phrase_for_the_page_the_nearest_word_and_a_second_one_that_is_near_too() {
    let h = seat();
    assert_eq!(h.get("Mood:main", "phrase"), J::Null, "nothing recent: no phrase (the page keeps its old header)");
    setup(&h, &[("a", basis(2)), ("b", basis(2))]);
    assert_eq!(h.get("Mood:main", "phrase"), json!("stuck"), "one word is all of it");
    let h2 = seat();
    setup(&h2, &[("a", basis(0)), ("b", basis(1))]);
    let ph = h2.get("Mood:main", "phrase"); let ph = ph.as_str().unwrap();
    assert!(ph == "calm and focused" || ph == "focused and calm", "two words as near as each other: {ph}");
    let h3 = seat();
    let mut v = basis(0); v[1] = 0.1;
    setup(&h3, &[("a", v)]);
    assert_eq!(h3.get("Mood:main", "phrase"), json!("calm"), "a word that is barely near is left out");
}

#[test]
fn the_vocabulary_is_wide_and_every_word_has_a_phrase_and_a_preset() {
    let h = seat();
    let words: Vec<String> = h.get("Mood:main", "words").as_array().unwrap().iter().map(|w| w.as_str().unwrap().to_string()).collect();
    assert_eq!(&words[..5], &WORDS[..], "the first five keep their places: the other tests read the blend by position");
    for w in ["bored", "happy", "excited", "tired", "worried", "frustrated", "confused", "proud", "sad", "angry", "lonely", "grateful", "hopeful", "surprised", "determined", "relaxed", "overwhelmed", "embarrassed", "amused"] {
        assert!(words.iter().any(|x| x == w), "{w} is a mood word");
    }
    let (ph, pr) = (h.get("Mood:main", "phrases"), h.get("Mood:main", "presets"));
    for w in &words {
        assert!(ph[w.as_str()].as_str().map(|t| t.len() > 12).unwrap_or(false), "{w} has a phrase the field can be measured against");
        for k in ["bright", "pace", "wires", "tint", "r", "g", "b"] { assert!(pr[w.as_str()][k].as_f64().is_some(), "{w} has the {k} dial"); }
    }
    let mut sorted = words.clone(); sorted.sort(); sorted.dedup();
    assert_eq!(sorted.len(), words.len(), "no word twice");
}

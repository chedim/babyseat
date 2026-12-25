//! Grammar words are labelled by the model and wire no recall edge (docs/semtext-and-legs.md, "Grammar words").
mod common;
use cliffvm::fields::LinkVal;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn host() -> common::PeerHost { host_at(&std::env::temp_dir().join(format!("grammar-{}-{}.sqlite3", std::process::id(), common::unique()))) }
fn host_at(store: &std::path::Path) -> common::PeerHost {
    let mut o = Options::new(Some(store.to_string_lossy().to_string()));
    o.effects = true;
    let h = common::open_with_http(o);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    h.load_app(&root.join("membrane/packs/boot.c1f"), true).unwrap();   // the first pack is the trusted one, as on the seat
    for n in ["cron", "fs", "peer", "llm_peer", "semtext", "fetch", "mentions", "grammar"] { h.load_pack(n, &std::fs::read_to_string(root.join(format!("membrane/packs/{n}.c1f"))).unwrap()).unwrap(); }
    h.rebuild();
    h
}
fn feed(h: &Host, rid: &str, state: &str, finish: &str, text: &str, calls: Option<J>) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!(state)); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!(finish));
    if state == "error" { reply.insert("error".into(), json!("it broke")); }
    if let Some(mut c) = calls {
        for one in c.as_array_mut().into_iter().flatten() {
            let goes = one["name"] == "edit" || one["name"] == "examine";
            if let Some(args) = one["arguments"].as_object_mut() { if goes && !args.contains_key("gate") { args.insert("gate".into(), json!("True")); } }
        }
        reply.insert("tool_calls".into(), c);
    }
    h.feed_val(&format!("claude::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.feed_val(&format!("claude::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": text}))), 1.0);
    h.pump();
}
/// the model answers with a call

#[test]
fn the_model_labels_the_words_once_and_a_grammar_word_wires_no_edge() {
    let h = host();
    h.born("membrane::Chat:main", "Chat", props(json!({"server": "claude"})), "person");
    for w in ["the", "quokka"] {
        h.born(&format!("Word:lemma:{w}"), "Word", props(json!({"lemma": w, "mentioned_in": [{"text": "Memory:a", "sentence": 0}]})), "person");
    }
    h.pump();
    h.born("Grammar:main", "Grammar", props(json!({"go": 1})), "person");
    for _ in 0..200 { h.pump(); if h.exists("membrane::LlmRequest:grammar-1") { break; } std::thread::sleep(std::time::Duration::from_millis(10)); }
    assert_eq!(h.get("membrane::LlmMsg:grammar-1:0", "content"), json!("quokka\nthe"), "every unlabelled word, asked once");
    feed(&h, "grammar-1", "done", "stop", "the\n", None);
    assert_eq!((h.get("Word:lemma:the", "grammar"), h.get("Word:lemma:quokka", "grammar")), (json!(true), json!(false)));
    assert_eq!(h.get("Word:lemma:the", "edge_rows"), json!(""), "a grammar word wires nothing");
    assert!(h.get("Word:lemma:quokka", "edge_rows").as_str().unwrap().contains("Memory:a"));
}

#[test]
fn an_error_answer_leaves_no_cell_of_the_request_and_the_words_are_not_asked_again_at_once() {
    let h = host();
    h.born("membrane::Chat:main", "Chat", props(json!({"server": "claude"})), "person");
    h.born("Word:lemma:quokka", "Word", props(json!({"lemma": "quokka", "mentioned_in": [{"text": "Memory:a", "sentence": 0}]})), "person");
    h.pump();
    h.born("Grammar:main", "Grammar", props(json!({"go": 1})), "person");
    for _ in 0..200 { h.pump(); if h.exists("membrane::LlmRequest:grammar-1") { break; } std::thread::sleep(std::time::Duration::from_millis(10)); }
    feed(&h, "grammar-1", "error", "", "", None);
    for c in ["membrane::LlmRequest:grammar-1", "membrane::LlmMsg:grammar-1:s", "membrane::LlmMsg:grammar-1:0"] { assert!(!h.exists(c), "{c} is gone"); }
    h.pump();
    assert!(h.get("Word:lemma:quokka", "grammar").is_null(), "nothing was labelled");
    assert!(!h.exists("membrane::LlmRequest:grammar-2") && !h.exists("membrane::LlmRequest:grammar-1"), "no second request on its own");
}

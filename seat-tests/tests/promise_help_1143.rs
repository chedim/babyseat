//! A promise is a Prediction (docs/reactor.md, "A promise is a Prediction"; operator 2026-12-26: Memo said "I will" again and again and nothing ran). The text the chat is shown
//! (the chat stage in `reactor.c1f`, `Help:staged`, `Help:chat`) must say: a promise is written as a Prediction in the same turn; with none, "I could not start this", never "I will"; and `advance` is the only way to rest. `PROMISE_HELP_REPO` names another tree (how the test is shown to fail on the files as they were).
use std::path::PathBuf;

fn repo() -> PathBuf { std::env::var("PROMISE_HELP_REPO").map(PathBuf::from).unwrap_or_else(|_| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap()) }
fn text(f: &str) -> String { std::fs::read_to_string(repo().join(f)).unwrap_or_else(|e| panic!("{f}: {e}")) }
const FILES: [&str; 3] = ["membrane/packs/reactor.c1f", "membrane/apps/barest.c1f/help/staged.md", "membrane/apps/barest.c1f/help/chat.md"];

#[test]
fn every_text_the_chat_is_shown_says_a_promise_is_written_as_a_prediction_in_the_same_turn() {
    for f in FILES {
        let t = text(f);
        assert!(t.contains("write a Prediction of it in the same turn") || t.contains("a promise is written as a Prediction in the same turn"), "{f}: a promise is a Prediction written in the same turn");
        assert!(t.contains("I could not start this"), "{f}: work that was not started is said as `I could not start this`");
    }
}

#[test]
fn no_text_the_chat_is_shown_tells_it_to_say_what_it_is_going_to_do() {
    for f in FILES {
        assert!(!text(f).contains("what you are going to do"), "{f}: `going to do` is a promise with nothing behind it");
    }
}

#[test]
fn the_chat_texts_say_advance_is_the_only_way_to_rest() {
    for f in ["membrane/apps/barest.c1f/help/staged.md", "membrane/apps/barest.c1f/help/chat.md"] {
        assert!(text(f).contains("`advance` is the only way to rest"), "{f}");
    }
}

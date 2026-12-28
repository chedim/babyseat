//! A text that names an entity, like `membrane::Chat:main.report`, is mentioned without a refusal (operator, 12-28: every lesson Memo's Teach call wrote was refused with "pack mentions can't write Chat (pack chat owns it)"): the identifier `Chat:main` is an entity key of the `Identifier` class, not a write to Chat.
mod common;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }

#[test]
fn a_text_that_names_a_chat_entity_is_mentioned_and_not_refused() {
    let store = std::env::temp_dir().join(format!("mention-id-{}-{}.sqlite3", std::process::id(), common::unique()));
    let mut o = Options::new(Some(store.to_string_lossy().to_string()));
    o.effects = true;
    let h = Host::open(o).unwrap();
    let r = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap();
    for (i, n) in common::seat_packs(&r, &[], &[]).iter().enumerate() { h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), i == 0).unwrap(); }
    h.rebuild();
    cliffvm::host::boot_started(&h, &props(json!({})), true);
    h.pump();
    h.born("Lesson:a", "SemText", props(json!({"text": "write membrane::Chat:main.report = {text, since} in a setter"})), "person");
    h.pump();
    h.write("Lesson:a", "mention", json!(true), "person");
    h.pump();
    h.pump();
    assert!(h.get("Lesson:a", "refused").is_null(), "refused: {}", h.get("Lesson:a", "refused"));
    assert!(h.get("Lesson:a", "mentioned").as_bool() == Some(true), "mentioned: {}", h.get("Lesson:a", "mentioned"));
}

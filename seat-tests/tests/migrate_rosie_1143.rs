//! A Rosie-era main chat (a message, its turn and response) becomes this build's two-way list (docs/rosie-migration.md).
mod common;
use cliffvm::host::{Host, Options};
use serde_json::{json, Value as J};

fn host() -> Host {
    let o = Options::new(Some(std::env::temp_dir().join(format!("migrate-{}-{}.sqlite3", std::process::id(), common::unique())).to_string_lossy().to_string()));
    let h = Host::open(o).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    h.load_app(&root.join("membrane/packs/boot.c1f"), true).unwrap();
    // stand-ins for the chat pack's classes: the pack under test only writes them
    h.load_pack("chat", "PACK chat 1\nChat.title getter: 'main'\nChatMessage.mid getter: after(this.eid, ':message:')\n").unwrap();
    h.load_pack("migrate_rosie", &std::fs::read_to_string(root.join("membrane/packs/migrate_rosie.c1f")).unwrap()).unwrap();
    h.rebuild();
    h
}
fn born(h: &Host, id: &str, kind: &str, mut p: J) {
    p["parents"] = json!(["cls:chat", format!("cls:{kind}")]);
    h.born(id, "Chat", p.as_object().unwrap().clone(), "person");
}
const M: &str = "membrane::Chat:main:message:";
fn until(h: &Host, what: impl Fn() -> bool) {
    for _ in 0..300 { h.pump(); if what() { return; } std::thread::sleep(std::time::Duration::from_millis(10)); }
}

#[test]
fn old_turns_become_a_linked_list_with_their_replies() {
    let h = host();
    born(&h, &format!("{M}100000-1"), "chatmessage", json!({"text": "yes", "at": 100.0}));
    born(&h, &format!("{M}100000-1:turn"), "chatturn", json!({"ended": 150.0}));
    born(&h, &format!("{M}100000-1:turn:response"), "chatresponse", json!({"text": "done that"}));
    born(&h, &format!("{M}100000-1:body"), "semtext", json!({"text": "yes"}));
    born(&h, &format!("{M}200000-2"), "chatmessage", json!({"text": "and?", "at": 200.0}));
    h.pump();
    h.born("Migrate:rosie", "Migrate", json!({"go": true}).as_object().unwrap().clone(), "person");
    until(&h, || h.get("membrane::Chat:main", "last") != J::Null);
    let (a, r, b) = (format!("{M}100000-1"), format!("{M}150000-p"), format!("{M}200000-2"));
    assert_eq!(h.get("membrane::Chat:main", "last"), json!(b));
    assert_eq!((h.get(&a, "prev"), h.get(&a, "next")), (J::Null, json!(r)));
    assert_eq!((h.get(&r, "prev"), h.get(&r, "next")), (json!(a), json!(b)));
    assert_eq!((h.get(&b, "prev"), h.get(&b, "next")), (json!(r), J::Null));
    assert_eq!((h.get(&r, "text"), h.get(&r, "sent_by"), h.get(&r, "at").as_f64()), (json!("done that"), json!("reactor"), Some(150.0)));
    assert_eq!(h.get("membrane::Chat:main", "last_person"), json!(b));
    assert!(h.get("membrane::Chat:main", "last_reply_at").as_f64().unwrap() >= 200.0, "nothing old waits for an answer");
}

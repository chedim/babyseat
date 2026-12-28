//! The chat is a peer (operator, 2026-12-28: "just register chat as peer please"): the seat writes `Peer:chat` at its start with a `purpose` and a `help`, like every peer, so the page of the default watcher lists it.
use cliffvm::host::{self, Host, Options};
use serde_json::Map;
use std::path::PathBuf;

fn repo() -> PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }

#[test]
fn the_chat_is_a_peer_with_a_purpose_and_a_help() {
    let h = Host::open({ let mut o = Options::new(None); o.effects = false; o }).unwrap();
    let r = repo();
    let list = std::fs::read_to_string(r.join("membrane/apps/barest.packs")).unwrap();
    for (i, n) in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).enumerate() {
        h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), i == 0).unwrap();
    }
    h.load_app(&r.join("membrane/apps/barest.c1f"), false).unwrap();
    h.rebuild();
    host::boot_started(&h, &Map::new(), true);
    h.pump();
    let purpose = h.get("Peer:chat", "purpose");
    assert!(purpose.as_str().map_or(false, |p| p.contains("membrane::Chat:main.report") && p.contains("membrane::Chat:main.unanswered")), "the purpose names the chat by its whole id (a bare Chat:main is another entity): {purpose}");
    assert_eq!(h.get("Peer:chat", "help"), serde_json::json!("Help:chat"));
}

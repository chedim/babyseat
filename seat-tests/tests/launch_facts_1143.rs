//! The launch facts `staged_peers`, `chat_server` and `chat_settings` (docs/messenger.md, "The first-use wizard") on an EMPTY store, on the REAL pack list of the release seat (membrane/apps/barest.packs): the model peers are staged and continuous, the chat is a reactor on that peer with its settings, and the peers are written BEFORE the chat's server (#1143; the staged run of 2026-12-24: the wizard pack imports `peer`, which the list did not carry, so the pack did not load and none of its rules ran).
mod common;

use cliffvm::host::{self, Host, Options};
use serde_json::{json, Map, Value as J};

fn repo() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap() }
fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }

fn seat(list_file: &str, facts: J) -> (Host, Vec<String>) {
    cliffvm::expr::set_eval_time_ms(Some(10_000));
    let mut o = Options::new(None);
    o.effects = false;
    let h = Host::open(o).unwrap();
    let r = repo();
    let mut msgs = vec![];
    let list = list_file.split('+').map(|f| std::fs::read_to_string(r.join(format!("membrane/apps/{f}"))).unwrap()).collect::<Vec<_>>().join("\n");
    for (i, n) in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).enumerate() {
        match h.load_app(&r.join(format!("membrane/packs/{n}.c1f")), i == 0) { Ok(l) => msgs.extend(l.msgs), Err(e) => msgs.push(format!("{n}: {e}")) }
    }
    h.rebuild();
    host::boot_started(&h, &props(facts), true);
    h.pump();
    (h, msgs)
}

#[test]
fn launch_facts_stage_the_model_peers_and_make_the_chat_a_reactor_on_the_first_start() {
    launch_facts_on("barest.packs"); launch_facts_on("graph.packs+seat.packs");
}

fn launch_facts_on(list: &str) {
    let (h, msgs) = seat(list, json!({"seat_default": "qwen4", "seat_name": "Memo", "staged_peers": ["legion-4b", "mac-35b"], "chat_server": "legion-4b", "chat_settings": {"max_new": 2048, "enable_thinking": false}}));
    assert!(msgs.is_empty(), "{list}: every pack of the list loads: {msgs:?}");
    for ns in ["legion-4b", "mac-35b"] {
        assert_eq!(h.get(&format!("Peer:{ns}"), "staged"), json!(true), "Peer:{ns}.staged");
        assert_eq!(h.get(&format!("Peer:{ns}"), "continuous"), json!(true), "Peer:{ns}.continuous");
    }
    assert_eq!(h.get("membrane::Chat:main", "server"), json!("legion-4b"));
    assert_eq!(h.get("membrane::Chat:main", "settings"), json!({"max_new": 2048, "enable_thinking": false}));
    assert_eq!(h.get("membrane::Chat:main", "parents"), json!(["cls:Chat", "cls:reactor"]));
}

/// the launcher knows the context it started a model with: the fact `peer_contexts` says it, so the size check (docs/reactor.md, "One check for every request") has a limit on a seat whose owner never wrote `Peer:<name>.context` by hand
#[test]
fn the_launch_fact_peer_contexts_gives_each_model_peer_its_context_when_it_has_none() {
    let (h, msgs) = seat("barest.packs", json!({"seat_default": "qwen4", "seat_name": "Memo", "staged_peers": ["legion-4b", "mac-35b"], "peer_contexts": {"legion-4b": 8192}}));
    assert!(msgs.is_empty(), "{msgs:?}");
    assert_eq!(h.get("Peer:legion-4b", "context"), json!(8192));
    assert_eq!(h.get("Peer:legion-4b", "limit"), json!(32768), "the limit is four characters a token");
    assert!(h.get("Peer:mac-35b", "context").is_null(), "a peer the fact does not name has none");
}

//! The os peer's help and docs say what the peer does (#1143; AGENTS.md rule 2: a doc says what the code does NOW). The peer (graphlink `graphlink-os/src/bridge.rs`, the `act` match) has two acts under a
//! Process, `:signal:<n>` (`signo`) and `:stdin:<n>` (`text`), and publishes `status`, `running`, `pid`, `rc`, `started`, `finished`, `output`, `errors` on the Process (and `delivered`, `result` on an act).
//! Every act kind and property the model-facing help and the docs name for it must be one of those: a promise the peer does not keep (`:read:`, `:close:`, `matched`, `exit`, ...) is a failing test here.
//! The peer's own test (`graphlink-os/tests/process.rs`, `the_peer_has_only_the_two_acts`) pins the other side: the others are refused.
use std::path::PathBuf;

/// the repository the files are read from (`OS_HELP_REPO` names another tree: how the test is shown to fail on the files as they were)
fn repo() -> PathBuf { std::env::var("OS_HELP_REPO").map(PathBuf::from).unwrap_or_else(|_| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap()) }
const FILES: [&str; 3] = ["membrane/apps/barest.c1f/help/os.md", "membrane/apps/barest.c1f/help/staged.md", "docs/entity-api.md"];
/// what the peer has (the peer's README and `bridge.rs`)
const ACTS: [&str; 2] = ["signal", "stdin"];
const ACT_PROPS: [&str; 4] = ["signo", "text", "delivered", "result"];
const PROCESS_PROPS: [&str; 12] = ["argv", "cwd", "env_from", "stdin", "stdin_from", "stdout_to", "timeout_s", "status", "running", "pid", "rc", "started"];
const PROCESS_READS: [&str; 2] = ["output", "errors"];

fn text(f: &str) -> String { std::fs::read_to_string(repo().join(f)).unwrap_or_else(|e| panic!("{f}: {e}")) }

#[test]
fn every_act_the_docs_name_under_a_process_is_one_the_peer_has() {
    for f in FILES {
        let t = text(f);
        let mut rest = t.as_str();
        while let Some(i) = rest.find("os::Process:") {
            rest = &rest[i + "os::Process:".len()..];
            let word: String = rest.chars().take_while(|c| !c.is_whitespace() && !"`\"'),;]}".contains(*c)).collect();
            let parts: Vec<&str> = word.split(':').collect();
            if parts.len() >= 2 && !parts[1].is_empty() && !parts[1].starts_with('<') && !parts[1].chars().all(|c| c.is_ascii_digit()) {
                assert!(ACTS.contains(&parts[1]), "{f} names the act `:{}:` under a Process; the peer has only {ACTS:?} (in `{word}`)", parts[1]);
            }
        }
    }
}

#[test]
fn the_docs_name_no_property_of_a_process_or_an_act_the_peer_does_not_publish() {
    for f in FILES {
        let t = text(f);
        for bad in ["quiet_ms", "matched", "['exit']", "[\"exit\"]", ":read:", ":close:"] {
            assert!(!t.contains(bad), "{f} names `{bad}`: the peer does not have it (the exit code is `rc`)");
        }
    }
    // what a Process says about itself, as the peer publishes it: the help names each of these (and `exit` is not among them)
    let os = text("membrane/apps/barest.c1f/help/os.md");
    for p in PROCESS_PROPS.iter().chain(PROCESS_READS.iter()).chain(ACT_PROPS.iter()) { assert!(os.contains(p), "help/os.md says what `{p}` is"); }
}

/// operator 2026-12-26: Memo read `Vm:legion-os.up` (there is none: the flag is `link`), rewrote a Process that had started (one-shot) and left a new one unattached
#[test]
fn the_os_help_says_the_peers_flag_is_link_a_started_process_is_refused_and_a_new_key_is_attached_in_the_same_edit() {
    let t = text("membrane/apps/barest.c1f/help/os.md");
    assert!(t.contains("`Vm:<ns>.link`") && t.contains("`up` is not a property"), "the up flag of a peer is `Vm:<ns>.link`");
    assert!(t.contains("a write to a Process that has started is refused"), "a started Process is refused a write");
    assert!(t.contains("use a NEW key and attach it in the same `edit`"), "the way out");
}

/// the peer publishes `output` (never `stdout`): the examples of a prediction on a Process read what exists, or they never come true
#[test]
fn the_prediction_examples_read_the_output_the_peer_publishes() {
    for f in ["membrane/packs/reactor.c1f", "membrane/apps/barest.c1f/help/staged.md", "docs/reactor.md"] {
        let t = text(f);
        assert!(!t.contains("uname-a'}['stdout']") && !t.contains("uname-a\\'}[\\'stdout") && !t.contains("uname-a.stdout"), "{f} reads `stdout` of a Process");
    }
}

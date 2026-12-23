//! Files and folders read by properties (#1143, docs/cliffvm.md): `File:<path>` and `Dir:<path>` only READ the disk; a file is written through the graphlink-fs peer (`fs::File:<path>`, tests/edit_pack.rs, tests/fs_peer_1143.rs).
mod common;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn dir() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("fs-props-{}-{}", std::process::id(), common::unique()));
    std::fs::create_dir_all(d.join("a")).unwrap();
    std::fs::create_dir_all(d.join("b")).unwrap();
    d.canonicalize().unwrap()
}
fn host() -> Host {
    let mut o = Options::new(Some(std::env::temp_dir().join(format!("fs-props-{}-{}.sqlite3", std::process::id(), common::unique())).to_string_lossy().to_string()));
    o.effects = true;
    let h = Host::open(o).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    h.load_app(&root.join("membrane/packs/boot.c1f"), true).unwrap();
    h.load_pack("fs", &std::fs::read_to_string(root.join("membrane/packs/fs.c1f")).unwrap()).unwrap();
    h.rebuild();
    h
}
fn until(h: &Host, what: impl Fn() -> bool) {
    for _ in 0..200 { h.pump(); if what() { return; } std::thread::sleep(std::time::Duration::from_millis(10)); }
}
fn read(p: &std::path::Path) -> String { std::fs::read_to_string(p).unwrap_or_else(|e| format!("<{e}>")) }

#[test]
fn a_change_made_on_disk_is_read_and_never_written_back() {
    let (h, d) = (host(), dir());
    let x = d.join("a/x.txt");
    std::fs::write(&x, "old\n").unwrap();
    let id = format!("File:{}", x.display());
    h.born(&id, "File", Map::new(), "person");
    until(&h, || h.get(&id, "content") == json!("old\n"));
    std::fs::write(&x, "outside\n").unwrap();
    h.write(&id, "seen", json!(1), "person");
    until(&h, || h.get(&id, "content") == json!("outside\n"));
    assert_eq!((h.get(&id, "content"), h.get(&id, "write_result")), (json!("outside\n"), J::Null), "nothing was written to the disk");
}

#[test]
fn a_folder_lists_its_entries_by_name() {
    let (h, d) = (host(), dir());
    let x = d.join("a/x.txt");
    std::fs::write(&x, "x\n").unwrap();
    let a = format!("Dir:{}/a", d.display());
    h.born(&a, "Dir", Map::new(), "person");
    until(&h, || h.get(&a, "names") == json!(["x.txt"]));
    assert_eq!(h.get(&a, "entries"), json!({"x.txt": format!("File:{}", x.display())}));
}

#[test]
fn a_files_content_is_not_read_when_nothing_reads_it() {
    let (h, d) = (host(), dir());
    let x = d.join("a/x.txt");
    std::fs::write(&x, "quokka\n").unwrap();
    let id = format!("File:{}", x.display());
    h.born(&id, "File", Map::new(), "person");
    for _ in 0..10 { h.pump(); std::thread::sleep(std::time::Duration::from_millis(10)); }
    let kept = h.snapshot().get(&id).map(|e| e.to_string()).unwrap_or_default();
    assert!(!kept.contains("quokka"), "nobody read it: {kept}");
    until(&h, || h.get(&id, "content") == json!("quokka\n"));
    assert_eq!(h.get(&id, "content"), json!("quokka\n"), "read when asked, and kept");
    assert_eq!(h.get(&id, "content"), json!("quokka\n"));
}

#[test]
fn writing_a_local_files_content_or_a_folders_entries_changes_nothing_on_the_disk() {
    let (h, d) = (host(), dir());
    let x = d.join("a/x.txt");
    std::fs::write(&x, "old\n").unwrap();
    let (id, a) = (format!("File:{}", x.display()), format!("Dir:{}/a", d.display()));
    h.born(&id, "File", Map::new(), "person");
    h.born(&a, "Dir", Map::new(), "person");
    until(&h, || h.get(&id, "content") == json!("old\n") && h.get(&a, "names") == json!(["x.txt"]));
    h.write(&id, "content", json!("new\n"), "person");
    h.write(&a, "entries", json!({"x.txt": J::Null}), "person");
    for _ in 0..25 { h.pump(); std::thread::sleep(std::time::Duration::from_millis(10)); }
    assert_eq!(read(&x), "old\n", "cliffvm has no file effect: the disk is the peer's");
    assert_eq!(h.get(&id, "write_result"), J::Null);
}

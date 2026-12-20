//! Files and folders by properties (#1143, docs/cliffvm.md): writing `File.content` writes the file, `+=` appends to it, and a folder's `entries` moves and deletes.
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
    h.load_pack("t", "PACK t 1\nIMPORT fs 1\nThing.go on-setter run:\n  WHEN this.go == 'write':\n    (this.file).content = 'new\\n'\n  ELSE WHEN this.go == 'append':\n    (this.file).content += 'one\\n'\n    (this.file).content += 'two\\n'\n  ELSE WHEN this.go == 'move':\n    (this.to).entries['moved.txt'] = this.file\n  ELSE WHEN this.go == 'delete':\n    (this.from).entries['x.txt'] = None\n").unwrap();
    h.rebuild();
    h
}
fn thing(h: &Host, d: &std::path::Path) {
    let p = d.display();
    h.born("Thing:t", "Thing", json!({"file": format!("File:{p}/a/x.txt"), "from": format!("Dir:{p}/a"), "to": format!("Dir:{p}/b")}).as_object().unwrap().clone() as Map<String, J>, "person");
    h.pump();
}
fn until(h: &Host, what: impl Fn() -> bool) {
    for _ in 0..200 { h.pump(); if what() { return; } std::thread::sleep(std::time::Duration::from_millis(10)); }
}
fn go(h: &Host, what: &str) { h.write("Thing:t", "go", json!(what), "person"); h.pump(); }
fn read(p: &std::path::Path) -> String { std::fs::read_to_string(p).unwrap_or_else(|e| format!("<{e}>")) }

#[test]
fn writing_content_writes_the_file_and_the_property_reads_the_disk() {
    let (h, d) = (host(), dir());
    let x = d.join("a/x.txt");
    std::fs::write(&x, "old\n").unwrap();
    thing(&h, &d);
    let id = format!("File:{}", x.display());
    h.born(&id, "File", Map::new(), "person");
    until(&h, || h.get(&id, "content") == json!("old\n"));
    go(&h, "write");
    until(&h, || read(&x) == "new\n" && h.get(&id, "content") == json!("new\n"));
    assert_eq!((read(&x), h.get(&id, "content")), ("new\n".to_string(), json!("new\n")));
}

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
fn appending_to_content_appends_to_the_file() {
    let (h, d) = (host(), dir());
    let x = d.join("a/x.txt");
    std::fs::write(&x, "old\n").unwrap();
    thing(&h, &d);
    go(&h, "append");
    until(&h, || read(&x) == "old\none\ntwo\n");
    assert_eq!(read(&x), "old\none\ntwo\n");
}

#[test]
fn a_folder_lists_its_entries_by_name_and_giving_one_a_file_moves_it_there() {
    let (h, d) = (host(), dir());
    let x = d.join("a/x.txt");
    std::fs::write(&x, "x\n").unwrap();
    thing(&h, &d);
    let (a, b) = (format!("Dir:{}/a", d.display()), format!("Dir:{}/b", d.display()));
    for id in [&a, &b] { h.born(id, "Dir", Map::new(), "person"); }
    until(&h, || h.get(&a, "names") == json!(["x.txt"]));
    assert_eq!(h.get(&a, "entries"), json!({"x.txt": format!("File:{}", x.display())}));
    go(&h, "move");
    let y = d.join("b/moved.txt");
    until(&h, || y.exists() && h.get(&a, "names") == json!([]) && h.get(&b, "names") == json!(["moved.txt"]));
    assert_eq!((x.exists(), read(&y), h.get(&a, "names"), h.get(&b, "names")), (false, "x\n".to_string(), json!([]), json!(["moved.txt"])));
}

#[test]
fn taking_an_entry_away_deletes_the_file() {
    let (h, d) = (host(), dir());
    let x = d.join("a/x.txt");
    std::fs::write(&x, "x\n").unwrap();
    thing(&h, &d);
    let a = format!("Dir:{}/a", d.display());
    h.born(&a, "Dir", Map::new(), "person");
    until(&h, || h.get(&a, "names") == json!(["x.txt"]));
    go(&h, "delete");
    until(&h, || !x.exists() && h.get(&a, "names") == json!([]));
    assert_eq!((x.exists(), h.get(&a, "names")), (false, json!([])));
}

#[test]
fn a_file_that_was_looked_at_before_it_existed_is_made_by_writing_its_content() {
    let (h, d) = (host(), dir());
    let x = d.join("a/new.txt");
    let id = format!("File:{}", x.display());
    h.born(&id, "File", Map::new(), "person");
    until(&h, || h.get(&id, "failed") != J::Null);
    h.write(&id, "content", json!("made\n"), "person");
    until(&h, || read(&x) == "made\n" && h.get(&id, "content") == json!("made\n"));
    assert_eq!(read(&x), "made\n", "{} {}", h.get(&id, "write_result"), h.get(&id, "refused"));
}

#[test]
fn a_files_content_is_not_read_when_nothing_reads_it() {
    let (h, d) = (host(), dir());
    let x = d.join("a/x.txt");
    std::fs::write(&x, "quokka\n").unwrap();
    thing(&h, &d);
    let id = format!("File:{}", x.display());
    h.born(&id, "File", Map::new(), "person");
    for _ in 0..10 { h.pump(); std::thread::sleep(std::time::Duration::from_millis(10)); }
    let kept = h.snapshot().get(&id).map(|e| e.to_string()).unwrap_or_default();
    assert!(!kept.contains("quokka"), "nobody read it: {kept}");
    until(&h, || h.get(&id, "content") == json!("quokka\n"));
    assert_eq!(h.get(&id, "content"), json!("quokka\n"), "read when asked, and kept");
    assert_eq!(h.get(&id, "content"), json!("quokka\n"));
}

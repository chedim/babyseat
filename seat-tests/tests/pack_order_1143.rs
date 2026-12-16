//! The packs load in the order of `apps/barest.packs` (one name per line; a seat that splits it into `graph.packs` then `seat.packs` keeps the same order); a pack whose IMPORT is not loaded before it is refused
//! ("imports chat 1, which isn't loaded"), and so is every pack that imports THAT one. 2026-12-16: `embed` (imports `chat`, the seat layer) sat in the graph layer, so on Memo
//! `embed` and `field` never became active, nothing was embedded after 2026-12-07 and the semantic recall ran on a frozen field.
use std::path::Path;

fn names(file: &str) -> Vec<String> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../membrane/apps").join(file);
    std::fs::read_to_string(&p).unwrap().lines().map(|l| l.trim()).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect()
}

#[test]
fn every_import_of_a_pack_is_loaded_before_it() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../membrane/packs");
    let order: Vec<String> = names("barest.packs");
    let mut bad = Vec::new();
    for (i, name) in order.iter().enumerate() {
        let text = std::fs::read_to_string(dir.join(format!("{name}.c1f"))).unwrap_or_else(|e| panic!("{name}.c1f: {e}"));
        for dep in text.lines().filter(|l| l.starts_with("IMPORT ")).filter_map(|l| l.split_whitespace().nth(1)) {
            if !order[..i].iter().any(|x| x == dep) { bad.push(format!("{name} imports {dep}, which is not loaded before it")); }
        }
    }
    assert!(bad.is_empty(), "\n{}\n", bad.join("\n"));
}

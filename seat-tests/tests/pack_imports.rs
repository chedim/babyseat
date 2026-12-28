//! A pack that writes a class it does not own must IMPORT the pack that owns it, or the engine refuses the write
//! (`pack X can't write SemText: add IMPORT semtext`). goalgraph_chat and goalgraph_lanes (now part of goalgraph) missed `IMPORT semtext`.
use std::path::Path;

/// (constructor written, pack that owns the class)
const OWNED: &[(&str, &str)] = &[("SemText(", "semtext")];

#[test]
fn a_pack_that_writes_a_class_imports_its_owner() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../membrane/packs");
    let mut bad = Vec::new();
    for e in std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()) {
        let p = e.path();
        if p.extension().map(|x| x != "c1f").unwrap_or(true) { continue; }
        let text = std::fs::read_to_string(&p).unwrap();
        let name = text.lines().next().unwrap_or("").split_whitespace().nth(1).unwrap_or("").to_string();
        let imports: Vec<&str> = text.lines().filter(|l| l.starts_with("IMPORT ")).filter_map(|l| l.split_whitespace().nth(1)).collect();
        for (ctor, owner) in OWNED {
            if name == *owner { continue; }
            let writes = text.lines().filter(|l| !l.trim_start().starts_with("--")).any(|l| l.contains(&format!("= {ctor}")));
            if writes && !imports.contains(owner) { bad.push(format!("{}: writes {}) but does not IMPORT {owner}", p.file_name().unwrap().to_string_lossy(), ctor.trim_end_matches('('))); }
        }
    }
    assert!(bad.is_empty(), "\n{}\n", bad.join("\n"));
}

/// the classes a pack declares a property on: `PROP C.p: type` or a getter `C.p getter: ...` (a setter on another pack's class is an override and does not declare)
fn declared_classes(text: &str) -> std::collections::BTreeSet<String> {
    text.lines().filter_map(|l| {
        let l = if let Some(r) = l.strip_prefix("PROP ") { r } else if l.split_whitespace().skip(1).take(3).any(|w| w == "getter" || w == "getter:") { l } else { return None };
        let head = l.split_whitespace().next()?;
        let (c, _) = head.split_once('.')?;
        (c.chars().next()?.is_ascii_uppercase() && c.chars().all(|x| x.is_ascii_alphanumeric())).then(|| c.to_string())
    }).collect()
}

/// a class belongs to the pack that declares it first: the mind pack must not declare a class of a pack it does not import (live 12-28: `Prediction` was the reactor's, the pack was refused, the seat had no mind: "pack mind: declares on Prediction, which belongs to pack reactor")
#[test]
fn the_mind_declares_no_class_of_a_pack_it_does_not_import() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../membrane/packs");
    let mind = std::fs::read_to_string(dir.join("mind.c1f")).unwrap();
    let imports: Vec<&str> = mind.lines().filter(|l| l.starts_with("IMPORT ")).filter_map(|l| l.split_whitespace().nth(1)).collect();
    let mine = declared_classes(&mind);
    let mut bad = Vec::new();
    for e in std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()) {
        let p = e.path();
        if p.extension().map(|x| x != "c1f").unwrap_or(true) || p.file_name().unwrap() == "mind.c1f" { continue; }
        let text = std::fs::read_to_string(&p).unwrap();
        let name = text.lines().next().unwrap_or("").split_whitespace().nth(1).unwrap_or("").to_string();
        if imports.contains(&name.as_str()) { continue; }
        for c in declared_classes(&text).intersection(&mine) { bad.push(format!("{c} is declared by pack {name} and by mind")); }
    }
    assert!(bad.is_empty(), "\n{}\n", bad.join("\n"));
}

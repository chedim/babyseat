//! A write lands on a declared property (cliffvm 0.8.6, docs/cliffvm.md "A write lands on a declared property"; operator, 2026-12-27: "we are not php or javascript").
//! The seat's packs write only properties some class declares: this reads every setter of the packs the seat loads (apps/graph.packs and apps/seat.packs) with the engine's own
//! parser and checks each write (`this.x = ...`, `('Class:id').x = ...`, a constructor `Class(a: ...)`) against the `PROP` lines, getters and setters of the packs. A refused write
//! inside a setter undoes the whole run without a word on the route: a page or a door route then waits for ever (Memo, 2026-12-27: /ui/fieldvm, /membrane/options, the pause post).
//! A write the engine declares itself (its vocabulary, its verbs, the classes it makes) is not checked; a write to an entity of another namespace (`http::`, `os::`) is its owner's.
use cliffvm::syntax::parse_full;
use std::collections::{BTreeSet, HashSet};

fn root() -> String { format!("{}/../membrane", env!("CARGO_MANIFEST_DIR")) }

fn pack_names() -> Vec<String> {
    let mut names: Vec<String> = vec![];
    for l in ["graph", "seat"] {
        for n in std::fs::read_to_string(format!("{}/apps/{l}.packs", root())).unwrap().split_whitespace() { if !names.iter().any(|x| x == n) { names.push(n.to_string()); } }
    }
    names
}

/// the class a literal entity id names: `membrane::Chat:main:message[id]:body` is a SemText, a `:message` of a chat a ChatMessage, a `:time` row a ChatLine
fn class_of(target: &str) -> Option<(String, Vec<String>)> {
    let t = target.trim().trim_start_matches('(').trim_end_matches(')').trim();
    let t = t.strip_prefix("membrane::").unwrap_or(t);
    let t = t.trim_start_matches('\'');
    let first = t.chars().next()?;
    if !first.is_ascii_uppercase() { return None; }
    let head: String = t.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
    let rest = &t[head.len()..];
    let mut cl = vec![head.clone()];
    if rest.ends_with(":body") || rest.contains(":body.") { cl.push("SemText".into()); }
    if rest.contains(":message[") || rest.contains(":message:") { cl.push("ChatMessage".into()); }
    if rest.contains(":time[") { cl.push("ChatLine".into()); }
    if head == "Banner" && rest.starts_with(":recall") { cl.push("RecallPart".into()); }
    if head == "Embed" && rest.starts_with(":queue") { cl.push("EmbedQueue".into()); }
    if head == "Embed" && rest.starts_with(":ask") { cl.push("EmbedAsk".into()); }
    Some((head, cl))
}

/// `Cls(a: 1, b: f(x, y))` → ("Cls", ["a", "b"]): the argument names at the top level
fn constructor(v: &str) -> Option<(String, Vec<String>)> {
    let v = v.trim();
    let open = v.find('(')?;
    let name = &v[..open];
    if name.is_empty() || !name.chars().next()?.is_ascii_uppercase() || !name.chars().all(|c| c.is_ascii_alphanumeric()) { return None; }
    let mut depth = 0i32; let mut quote: Option<char> = None; let mut args = vec![]; let mut cur = String::new();
    for c in v[open + 1..].chars() {
        if let Some(q) = quote { cur.push(c); if c == q { quote = None; } continue; }
        match c {
            '\'' | '"' => { quote = Some(c); cur.push(c); }
            '(' | '[' | '{' => { depth += 1; cur.push(c); }
            ')' | ']' | '}' => { if depth == 0 { break; } depth -= 1; cur.push(c); }
            ',' if depth == 0 => { args.push(std::mem::take(&mut cur)); }
            _ => cur.push(c),
        }
    }
    args.push(cur);
    let names = args.iter().filter_map(|a| { let a = a.trim(); let (k, _) = a.split_once(':')?; let k = k.trim(); if !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { Some(k.to_string()) } else { None } }).collect();
    Some((name.to_string(), names))
}

#[test]
fn every_property_a_pack_writes_is_declared() {
    let mut declared: HashSet<(String, String)> = HashSet::new();
    let mut by_prop: HashSet<String> = HashSet::new();
    let mut packs = vec![];
    let mut sources: Vec<(String, String)> = pack_names().into_iter().map(|n| { let s = std::fs::read_to_string(format!("{}/packs/{n}.c1f", root())).unwrap(); (n, s) }).collect();
    // the packs of the barest app that the seat itself runs (the others import `dom` and run in the page's engine, with the classes of the page's host: not these)
    let mut app: Vec<_> = std::fs::read_dir(format!("{}/apps/barest.c1f", root())).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "c1f") && !std::fs::read_to_string(p).unwrap().lines().any(|l| l.starts_with("IMPORT dom"))).collect();
    app.sort();
    for p in app { sources.push((format!("barest.c1f/{}", p.file_stem().unwrap().to_string_lossy()), std::fs::read_to_string(&p).unwrap())); }
    for (n, src) in sources {
        let p = parse_full(&src).unwrap_or_else(|e| panic!("{n}: {e}"));
        for x in &p.props { declared.insert((x.cls.clone(), x.prop.clone())); by_prop.insert(x.prop.clone()); }
        for x in &p.getters { declared.insert((x.cls.clone(), x.prop.clone())); by_prop.insert(x.prop.clone()); }
        for x in &p.setters { declared.insert((x.cls.clone(), x.prop.clone())); by_prop.insert(x.prop.clone()); }
        for v in &p.verbs { declared.insert((v.cls.clone(), v.verb.clone())); }
        packs.push((n, p));
    }
    for (c, v) in cliffvm::drivers::VERBS.iter() { declared.insert((c.to_string(), v.to_string())); }
    let engine: HashSet<&str> = cliffvm::host::ENGINE_VOCAB.iter().copied().collect();
    let made = ["Vm", "LinkWrite", "Peer", "Stats", "Activity", "Pack", "Environment"];
    let ok = |cls: &[String], prop: &str| -> bool {
        matches!(prop, "parents" | "refused" | "outbox" | "due" | "retire" | "failed" | "v") || engine.contains(prop) || prop == "(new)"
            || cls.iter().any(|c| (c == "Memory" && declared.contains(&("SemText".to_string(), prop.to_string()))) || made.contains(&c.as_str()) || declared.contains(&(c.clone(), prop.to_string())) || declared.contains(&("Entity".to_string(), prop.to_string())))
    };
    let mut bad: BTreeSet<String> = BTreeSet::new();
    for (n, p) in &packs {
        // the reactor class writes about 130 properties no class declares: the phase work replaces it, and a chat that is not a reactor (Memo's, `parents = ['cls:Chat']`) never runs it. Not
        // declared and not checked until the operator decides its fate (open since 2026-12-27); every other pack of the seat is.
        if n == "reactor" { continue; }
        let mut all: Vec<(String, String, String, String)> = vec![];   // (setter, target, prop, value)
        for s in &p.setters {
            let mut ws: Vec<&(String, String, String)> = s.writes.iter().collect();
            for (_, w) in &s.els { ws.extend(w.iter()); }
            for w in ws { all.push((format!("{}.{}", s.cls, s.prop), w.0.clone(), w.1.clone(), w.2.clone())); }
        }
        for (setter, target, prop, value) in all {
            if matches!(target.as_str(), "LET" | "FOR" | "END" | "ELSE") || target.is_empty() { continue; }
            // an `APPLY` block's writes are the setter's own (`APPLY.this.x`)
            let (target, prop) = if target == "APPLY" { ("this".to_string(), prop.strip_prefix("this.").unwrap_or(&prop).to_string()) } else { (target, prop) };
            // a property named by an expression (`(entity).[name]`, `(gone)`) is the engine's to check when it runs: the pack cannot declare it
            if prop.starts_with('[') || prop.starts_with('(') && prop != "(new)" { continue; }
            // a write through a value that is another graph's entity: the camera of the render peer's surface
            if n == "orbit" && target.contains("this.camera") { continue; }
            let foreign = { let t = target.trim().trim_start_matches('(').trim_start_matches('\''); (t.contains("::") && !t.starts_with("membrane::")) || (t.contains("+ '::") || t.contains("::' +") ) };
            if foreign { continue; }
            let own_cls = setter.split('.').next().unwrap().to_string();
            let classes: Vec<String> = if target == "this" { vec![own_cls.clone()] } else { class_of(&target).map(|c| c.1).unwrap_or_default() };
            // a constructor: the made class and its arguments
            if prop == "(new)" {
                if let Some((cls, args)) = constructor(&value) {
                    let mut cl = classes.clone(); cl.push(cls.clone());
                    for a in args { if !ok(&cl, &a) { bad.insert(format!("{n}: {setter}: {target} = {cls}(..{a}: ..): `{a}` is declared by no class of {}", cl.join("/"))); } }
                }
                continue;
            }
            if classes.is_empty() { if !by_prop.contains(&prop) && !ok(&[], &prop) { bad.insert(format!("{n}: {setter}: ({target}).{prop}: declared by no class at all")); } continue; }
            if !ok(&classes, &prop) { bad.insert(format!("{n}: {setter}: {target}.{prop}: declared by no class of {}", classes.join("/"))); }
        }
    }
    assert!(bad.is_empty(), "{} writes to a property no class declares:\n{}", bad.len(), bad.iter().cloned().collect::<Vec<_>>().join("\n"));
}

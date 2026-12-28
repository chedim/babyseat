//! `GET /membrane/options` reads the models the seat already has: the door asks the router for the backend's live list (a fetch, a second of waiting) only when there are none, or for a POST (operator, 12-28: the page's boot read took a second every call).
use cliffvm::fields::Fields;
use cliffvm::store::Store;
use cliffvm::vm::{Core, Host};
use serde_json::{json, Value as J};

struct H;
impl Host for H {
    fn resolve(&self, s: &str) -> Option<String> { Some(s.to_string()) }
    fn resolve_exact(&self, s: &str) -> Option<String> { Some(s.to_string()) }
    fn dispatch(&self, _: &str, _: &str) -> Option<String> { None }
    fn vel(&self, _: &str, _: f64, _: f64) -> bool { false }
    fn align(&self, _: &str, _: f64) -> bool { false }
    fn live(&self, _: &str, _: bool) -> Option<String> { None }
}

fn dir() -> std::path::PathBuf {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!("door_bad_json_{}_{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// One POST through the door packs: -> (the request's props after the engine settled, the data dir)
fn ask(method: &str, path: &str, body: &str, models: bool) -> (serde_json::Map<String, J>, std::path::PathBuf) {
    let d = dir();
    let mut f = Fields::goalgraph();
    // every shipped pack, in dependency order (a pack whose import is not loaded yet waits for the next pass)
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../membrane/packs");
    let mut todo: Vec<(String, String)> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "c1f"))
        .map(|p| (p.file_stem().unwrap().to_string_lossy().to_string(), std::fs::read_to_string(&p).unwrap())).collect();
    todo.sort();
    while !todo.is_empty() {
        let before = todo.len();
        todo.retain(|(n, t)| f.set_pack(n, t).is_err());
        if todo.len() == before { break; /* a pack that needs more than the packs (about) is left out */ }
    }
    let mut c = Core::new();
    let p = d.join("field.sqlite3").to_str().unwrap().to_string();
    { let c = rusqlite::Connection::open(&p).unwrap(); c.pragma_update(None, "journal_mode", "WAL").unwrap();
      c.execute_batch("CREATE TABLE IF NOT EXISTS c_field (k TEXT PRIMARY KEY, body TEXT NOT NULL, cls TEXT, updated REAL NOT NULL DEFAULT 0);").unwrap(); }
    c.store = Some(Store::with_exec(&p, std::sync::Arc::new(cliffvm::sqlexec::NativeSqlExec::new(&p).unwrap())));
    c.load("Boot:seat".into(), "Boot".into(), json!({"ui_dir": "/x", "facts": {"seat_data_dir": d.to_str().unwrap()}}).as_object().unwrap().clone(), None, 0.0);
    let req = json!({"method": method, "query": "", "headers": {}, "peer": "127.0.0.1:5", "path": path, "conn": 7, "body": body, "authed": true, "sub": "admin", "claims": {"sub": "admin"}});
    let mut seq = 1;
    f.rebuild(&mut c, 1.0, &mut seq);
    if models { c.load("Model:a".into(), "Model".into(), json!({"name": "a", "backend": "ollama", "listed": true}).as_object().unwrap().clone(), None, 0.0); f.settle(&mut c, &H, 2.0, &mut seq); }
    c.store.as_ref().unwrap().push_inbound("Request:1".into(), "Request".into(), req.as_object().unwrap().clone());
    let wt = c.store.as_ref().unwrap().waiter();
    let t = std::time::Instant::now();
    let mut n = 0;
    loop {
        n += 1; if n > 40 { break; }
        f.settle(&mut c, &H, 3.0, &mut seq);
        if c.docs["Request:1"].props.get("reply").map_or(false, |r| !r.is_null()) || t.elapsed().as_secs() >= 5 { break; }
        wt.wait(Some(std::time::Duration::from_millis(20)));
    }
    f.settle(&mut c, &H, 4.0, &mut seq);
    (c.docs["Request:1"].props.clone(), d)
}


#[test]
fn a_get_of_the_options_with_models_known_asks_the_backend_nothing() {
    let (p, _) = ask("GET", "/membrane/options", "", true);
    assert_ne!(p.get("models_asked"), Some(&json!(true)), "the models are known: {:?}", p.get("models_asked"));
}

#[test]
fn a_get_of_the_options_with_no_models_asks_the_backend_once() {
    let (p, _) = ask("GET", "/membrane/options", "", false);
    assert_eq!(p.get("models_asked"), Some(&json!(true)), "nothing is known: the list is asked");
}

#[test]
fn a_post_of_the_options_still_asks_the_backend_for_the_live_list() {
    let (p, _) = ask("POST", "/membrane/options", "{\"self_cpu_share\": 0.5}", true);
    assert_eq!(p.get("models_asked"), Some(&json!(true)), "a post checks against the live list");
}

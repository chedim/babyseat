//! The Reactor asks the model through the model peers (docs/reactor.md, "Where it runs"): an `LlmMsg` and an `LlmRequest` when what the model is shown changes, the answer of the request is the reply.
mod common;
use cliffvm::fields::LinkVal;
use cliffvm::host::{Host, Options};
use serde_json::{json, Map, Value as J};

fn props(v: J) -> Map<String, J> { v.as_object().unwrap().clone() }
fn host() -> Host { host_at(&std::env::temp_dir().join(format!("reactor-ask-{}-{}.sqlite3", std::process::id(), common::unique()))) }
fn host_at(store: &std::path::Path) -> Host { host_clock(store, None) }
/// the fake clock of a test: seconds, moved by the test (nothing sleeps)
type Time = std::sync::Arc<std::sync::atomic::AtomicU64>;
fn at_time(h: &Time, t: f64) { h.store(t.to_bits(), std::sync::atomic::Ordering::SeqCst); }
/// the clock moves and the host's tick (every second on the seat) wakes what reads it
fn go(h: &Host, c: &Time, t: f64) { at_time(c, t); h.tick(); h.pump(); }
fn host_timed() -> (Host, Time) {
    let t: Time = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(1000f64.to_bits()));
    let h = host_clock(&std::env::temp_dir().join(format!("reactor-ask-{}-{}.sqlite3", std::process::id(), common::unique())), Some(t.clone()));
    (h, t)
}
fn host_clock(store: &std::path::Path, time: Option<Time>) -> Host {
    let mut o = Options::new(Some(store.to_string_lossy().to_string()));
    o.effects = true;
    if let Some(t) = time { o.clock = Box::new(move || f64::from_bits(t.load(std::sync::atomic::Ordering::SeqCst))); }
    let h = Host::open(o).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    h.load_app(&root.join("membrane/packs/boot.c1f"), true).unwrap();   // the first pack is the trusted one, as on the seat
    for n in ["cron", "fs", "llm_peer", "semtext", "fetch", "mentions", "reactor"] { h.load_pack(n, &std::fs::read_to_string(root.join(format!("membrane/packs/{n}.c1f"))).unwrap()).unwrap(); }
    h.rebuild();
    h
}
fn reactor(h: &Host) {
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "settings": {"max_new": 7}, "stack": [{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a thing"}]})), "person");
    h.pump();
}
fn reactor_at_bottom(h: &Host) {
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "returns": "text"})), "person");
    h.pump();
}
fn feed(h: &Host, rid: &str, state: &str, finish: &str, text: &str, calls: Option<J>) {
    let mut reply = Map::new();
    reply.insert("state".into(), json!(state)); reply.insert("chunks".into(), json!(1)); reply.insert("finish".into(), json!(finish));
    if state == "error" { reply.insert("error".into(), json!("it broke")); }
    if let Some(mut c) = calls {
        for one in c.as_array_mut().into_iter().flatten() {
            let goes = one["name"] == "edit" || one["name"] == "examine";
            if let Some(args) = one["arguments"].as_object_mut() { if goes && !args.contains_key("gate") { args.insert("gate".into(), json!("True")); } }
        }
        reply.insert("tool_calls".into(), c);
    }
    h.feed_val(&format!("claude::Reply:{rid}"), LinkVal::Props(reply), 1.0);
    h.feed_val(&format!("claude::Chunk:{rid}:0"), LinkVal::Props(props(json!({"text": text}))), 1.0);
    h.pump();
}
/// the model answers with a call
fn call(h: &Host, rid: &str, name: &str, arguments: J) { feed(h, rid, "done", "tool_calls", "", Some(json!([{"name": name, "arguments": arguments}]))); }
/// a later round of the same step: it says what it keeps (`think`), then calls
fn again(h: &Host, rid: &str, name: &str, arguments: J) { feed(h, rid, "done", "tool_calls", "", Some(json!([{"name": "think", "arguments": {"notes": "kept"}}, {"name": name, "arguments": arguments}]))); }
/// the model returns what the frame expects: an object of slots (an edit frame), or a text (an examine frame, a chat)
fn ret_slots(h: &Host, rid: &str, slots: J) { call(h, rid, "return", json!({"value": slots, "why": "t"})); }
fn ret_text(h: &Host, rid: &str, text: &str) { call(h, rid, "return", json!({"value": text, "why": "t"})); }
/// the model answers with words and no call
fn prose(h: &Host, rid: &str, text: &str) { feed(h, rid, "done", "stop", text, None); }

/// the targets of the stack, bottom first
fn tops(h: &Host) -> Vec<String> { h.get("Reactor:1", "stack").as_array().unwrap().iter().map(|f| f["t"].as_str().unwrap().to_string()).collect() }

fn two_frames(h: &Host) {
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "stack": [{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a"}]})), "person");
    h.pump();
}

#[test]
fn a_change_of_what_the_model_is_shown_writes_a_request_with_the_prompt_the_five_tools_and_keeps_it_open() {
    let h = host();
    reactor(&h);
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-1"));
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-1", "server"), json!("claude"));
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-1", "settings"), json!({"max_new": 7}), "the owner's settings go on the request");
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-1", "tools"), json!(["membrane::LlmTool:Reactor-1-1:0", "membrane::LlmTool:Reactor-1-1:1", "membrane::LlmTool:Reactor-1-1:2", "membrane::LlmTool:Reactor-1-1:3", "membrane::LlmTool:Reactor-1-1:4", "membrane::LlmTool:Reactor-1-1:5", "membrane::LlmTool:Reactor-1-1:6", "membrane::LlmTool:Reactor-1-1:7"]));
    assert_eq!(h.get("membrane::LlmTool:Reactor-1-1:6", "spec")["function"]["name"], json!("fork"));
    assert!(h.get("membrane::LlmTool:Reactor-1-1:6", "spec")["function"]["parameters"]["required"].as_array().unwrap().contains(&json!("gate")));
    assert_eq!(h.get("membrane::LlmTool:Reactor-1-1:0", "spec")["function"]["name"], json!("edit"));
    assert_eq!(h.get("membrane::LlmTool:Reactor-1-1:1", "spec")["function"]["name"], json!("return"));
    assert_eq!(h.get("membrane::LlmTool:Reactor-1-1:2", "spec")["function"]["name"], json!("hold"));
    assert_eq!(h.get("membrane::LlmTool:Reactor-1-1:3", "spec")["function"]["name"], json!("examine"));
    assert_eq!(h.get("membrane::LlmTool:Reactor-1-1:4", "spec")["function"]["name"], json!("recall"));
    assert_eq!(h.get("membrane::LlmTool:Reactor-1-1:5", "spec")["function"]["name"], json!("think"));
    for i in [0, 3] { assert!(h.get(&format!("membrane::LlmTool:Reactor-1-1:{i}"), "spec")["function"]["parameters"]["required"].as_array().unwrap().contains(&json!("gate")), "tool {i}"); }
    for i in 0..5 { assert!(h.get(&format!("membrane::LlmTool:Reactor-1-1:{i}"), "spec")["function"]["parameters"]["properties"]["why"].is_object(), "tool {i} carries a why"); }
    let p = h.get("Reactor:1", "prompt");
    assert_eq!(h.get("membrane::LlmMsg:Reactor-1-1:0", "content"), p);
    assert_eq!(h.get("membrane::LlmMsg:Reactor-1-1:0", "role"), json!("user"));
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-1"), "nothing more is asked while a request is open");
}

#[test]
fn the_system_message_is_the_general_prompt_then_the_class_prompt_and_is_retired_with_the_round() {
    let h = host();
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "stack": [{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a thing"}]})), "person");
    h.pump();
    assert_eq!(h.get("membrane::LlmRequest:Reactor-1-1", "messages"), json!(["membrane::LlmMsg:Reactor-1-1:s", "membrane::LlmMsg:Reactor-1-1:0"]));
    let sys = h.get("membrane::LlmMsg:Reactor-1-1:s", "content");
    let sys = sys.as_str().unwrap();
    assert_eq!(h.get("membrane::LlmMsg:Reactor-1-1:s", "role"), json!("system"));
    assert!(sys.starts_with("You are a self-modifying programmable dynamic graph"), "no name is set in this host: {sys}");
    assert!(sys.contains("external\" classes that are provided by graph peers") && sys.contains("spawning os:Process entities (Help:os)") && sys.contains("(Help:chat)") && sys.contains("Help:index, the main index"), "{sys}");
    assert!(sys.contains("To finish a frame, call the return tool with the value its RETURN line asks for") && sys.contains("Lamp:z.level: 1 -> 3"), "{sys}");
    assert!(!sys.contains("\n\n\n"), "no class text: nothing is added");
    ret_slots(&h, "Reactor-1-1", json!({"n": 5}));
    assert!(!h.exists("membrane::LlmMsg:Reactor-1-1:s"), "the instruction of the round is retired too");
}

#[test]
fn the_system_prompt_carries_the_text_of_the_mode_the_model_is_in_and_not_the_other_modes() {
    let sys_of = |frames: J| {
        let h = host();
        h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
        h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "stack": frames})), "person");
        h.pump();
        h.get("membrane::LlmMsg:Reactor-1-1:s", "content").as_str().unwrap().to_string()
    };
    let bottom = json!([{"t": "Reactor:1", "c": ""}]);
    let edit = json!([{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a", "k": "edit"}]);
    let exam = json!([{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a", "k": "examine"}]);
    let rec = json!([{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a", "k": "recall"}]);
    let modes = ["Reacting: you react", "Editing: you were sent here", "Examining: you were sent here", "Recalling: you were sent here"];
    for (frames, mine) in [(bottom, 0), (edit, 1), (exam, 2), (rec, 3)] {
        let sys = sys_of(frames);
        for (i, m) in modes.iter().enumerate() { assert_eq!(sys.contains(m), i == mine, "mode {mine}, text {m}: {sys}"); }
        assert!(sys.contains("Help:index, the main index") && sys.contains("To finish a frame, call the return tool") && sys.contains("edit `Memory:<short-name>` and return its `text` slot") && sys.contains("There is no shell") && sys.contains("`Dir:<path>`") && sys.contains("`os::Process:<key>`"), "the general text is in every mode");
        assert!(sys.contains("HelpBody:<topic> is the page Help:<topic>"), "a recall hit from a help page says which page it is");
        assert!(sys.contains("you CAN run any command: write `spawn` = {id, argv, cwd}"), "a fresh turn knows how to run a command: {sys}");
        assert!(!sys.contains("To run a program"), "the recipe for a program is in Help:os, not in every message: {sys}");
    }
    assert!(sys_of(json!([{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a", "k": "edit"}])).contains("Lamp:z.level: 1 -> 3"), "the example is the edit mode's");
    assert!(sys_of(json!([{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a", "k": "edit"}])).contains("its result is its receipt"), "a receipt that is there is read, not waited for");
    assert!(!sys_of(json!([{"t": "Reactor:1", "c": ""}])).contains("Lamp:z.level"), "the other modes do not carry it");
}

#[test]
fn the_model_is_not_asked_about_an_entity_whose_ask_is_not_ready_until_it_is() {
    let h = host();
    h.load_pack("room2", "PACK room2 1\nIMPORT reactor 1\nRoom2.ask_ready getter: this.go == True\n").unwrap();
    h.rebuild();
    h.born("Room2:a", "Room2", props(json!({"parents": ["cls:room2", "cls:reactor"], "server": "claude", "returns": "text"})), "person");
    h.pump();
    for _ in 0..5 { std::thread::sleep(std::time::Duration::from_millis(40)); h.pump(); }
    assert_eq!(h.get("Room2:a", "open"), J::Null, "the entity says its ask is not ready: nothing is asked");
    h.write("Room2:a", "go", json!(true), "person");
    h.pump();
    assert_ne!(h.get("Room2:a", "open"), J::Null, "ready: asked");
    let open = h.get("Room2:a", "open");
    let said = h.get(&format!("membrane::LlmMsg:{}:0", open.as_str().unwrap()), "content").to_string();
    assert!(said.contains("ask_ready = True") && !said.contains("ask_ready = False"), "the ask shows the state it was released by: {said}");
}

#[test]
fn only_the_uncovered_getters_of_an_entity_are_shown_not_the_rows_another_getter_builds_on() {
    let h = host();
    h.load_pack("note2", "PACK note2 1\nIMPORT reactor 1\nBox.rows getter: 'x' * 50\nBox.answer getter: this.rows + '!'\n").unwrap();
    h.rebuild();
    h.born("Box:n", "Box", props(json!({"parents": ["cls:box"]})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"parents": ["cls:reactor"], "server": "claude", "returns": "text", "stack": [{"t": "Reactor:1", "c": "", "k": "edit"}, {"t": "Box:n", "c": "a box", "k": "examine"}]})), "person");
    h.pump();
    let said = h.get("Reactor:1", "prompt").to_string();
    assert!(said.contains("Box:n.answer") && !said.contains("Box:n.rows"), "the getter at the end of the chain is shown, the row it builds on is not: {said}");
}

#[test]
fn the_text_of_an_entity_is_shown_though_a_summary_getter_reads_it() {
    let h = host();
    h.load_pack("note4", "PACK note4 1\nIMPORT reactor 1\nPage.text getter: 'the content of the page'\nPage.summary getter: 'a page: ' + this.text\n").unwrap();
    h.rebuild();
    h.born("Page:n", "Page", props(json!({"parents": ["cls:page"]})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"parents": ["cls:reactor"], "server": "claude", "returns": "text", "stack": [{"t": "Reactor:1", "c": "", "k": "edit"}, {"t": "Page:n", "c": "a page", "k": "examine"}]})), "person");
    h.pump();
    let said = h.get("Reactor:1", "prompt").to_string();
    assert!(said.contains("Page:n.text = 'the content of the page'"), "the content is shown: {said}");
}

#[test]
fn an_examine_with_fields_shows_exactly_those_rows_hidden_ones_included_and_the_reason_of_one_with_no_value() {
    let h = host();
    h.load_pack("note5", "PACK note5 1\nIMPORT reactor 1\nBox.rows getter: 'x' + 'xx'\nBox.answer getter: this.rows + '!'\n").unwrap();
    h.rebuild();
    h.born("Box:n", "Box", props(json!({"parents": ["cls:box"]})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"parents": ["cls:reactor"], "server": "claude", "returns": "text", "stack": [{"t": "Reactor:1", "c": "", "k": "edit"}, {"t": "Box:n", "c": "a box", "k": "examine", "f": ["rows", "nothing_here"]}]})), "person");
    h.pump();
    let said = h.get("Reactor:1", "prompt").to_string();
    assert!(said.contains("Box:n.rows = 'xxx'"), "the named hidden row is shown with its value: {said}");
    assert!(said.contains("Box:n.nothing_here = 'absent"), "a name with no value says why: {said}");
    assert!(!said.contains("Box:n.answer"), "and nothing else is: {said}");
}

#[test]
fn an_examine_of_the_entity_the_frame_is_on_with_fields_changes_the_rows_it_shows_and_pushes_nothing() {
    let h = host();
    h.load_pack("note6", "PACK note6 1\nIMPORT reactor 1\nBox.rows getter: 'x' + 'xx'\nBox.answer getter: this.rows + '!'\n").unwrap();
    h.rebuild();
    h.born("Box:n", "Box", props(json!({"parents": ["cls:box"]})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"parents": ["cls:reactor"], "server": "claude", "returns": "text", "stack": [{"t": "Reactor:1", "c": "", "k": "edit"}, {"t": "Box:n", "c": "a box", "k": "examine"}]})), "person");
    h.pump();
    assert!(!h.get("Reactor:1", "prompt").to_string().contains("Box:n.rows"), "the default view hides the row");
    let rid = h.get("Reactor:1", "open");
    call(&h, rid.as_str().unwrap(), "examine", json!({"targets": ["Box:n"], "why": "see the row", "fields": ["rows"]}));
    assert_eq!(tops(&h), vec!["Reactor:1", "Box:n"], "no frame was pushed");
    assert!(h.get("Reactor:1", "prompt").to_string().contains("Box:n.rows = 'xxx'"), "{}", h.get("Reactor:1", "prompt"));
    assert_eq!(h.get("Reactor:1", "flaw"), J::Null, "not an error");
    let rid = h.get("Reactor:1", "open");
    call(&h, rid.as_str().unwrap(), "examine", json!({"targets": ["Box:n"], "why": "again"}));
    assert!(h.get("Reactor:1", "flaw").as_str().unwrap().contains("goes to the entity you are already on"), "without fields it is still the error: {}", h.get("Reactor:1", "flaw"));
}

/// the model answers with several calls at once (a fan-out)
fn calls(h: &Host, rid: &str, cs: J) { feed(h, rid, "done", "tool_calls", "", Some(cs)); }
fn fan_host() -> Host {
    let h = host();
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Thing:b", "Thing", props(json!({"n": 2})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"parents": ["cls:reactor"], "server": "claude", "returns": "text"})), "person");
    h.pump();
    h
}
fn two_examines() -> J { json!([{"name": "examine", "arguments": {"targets": ["Thing:a"], "why": "a"}}, {"name": "examine", "arguments": {"targets": ["Thing:b"], "why": "b"}}]) }

/// the request a job of a multicall has open
fn job(h: &Host, rid: &str, i: usize) -> String { h.get(&format!("Reactor:job-{rid}-{i}"), "open").as_str().unwrap_or_else(|| panic!("job {i} is not asked")).to_string() }
fn results(h: &Host) -> Vec<String> { h.get("Reactor:1", "stack")[0]["m"].as_array().unwrap().iter().skip(1).map(|x| x["content"].as_str().unwrap().to_string()).collect() }

#[test]
fn several_calls_in_one_answer_run_at_the_same_time_and_the_caller_gets_one_result_per_call_in_order() {
    let h = fan_host();
    calls(&h, "Reactor-1-1", two_examines());
    h.pump();
    let (a, b) = (job(&h, "Reactor-1-1", 0), job(&h, "Reactor-1-1", 1));
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "the caller waits");
    assert!(h.get("Reactor:job-Reactor-1-1-1", "prompt").as_str().unwrap().starts_with("Examining Thing:b"));
    ret_text(&h, &b, "found b");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "one is still out");
    ret_text(&h, &a, "found a");
    h.pump();
    let m = h.get("Reactor:1", "stack")[0]["m"].clone();
    let roles: Vec<&str> = m.as_array().unwrap().iter().map(|x| x["role"].as_str().unwrap()).collect();
    assert_eq!(roles, vec!["assistant", "tool", "tool"], "{m}");
    assert_eq!(results(&h), vec!["found a", "found b"], "in the order of the calls, not of the returns");
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "asked once, with both");
    assert!(!h.exists("Reactor:job-Reactor-1-1-0") && !h.exists("ForkReport:Reactor-1-1-0"), "the jobs and their reports are gone");
}

#[test]
fn a_call_that_names_an_earlier_one_waits_for_it_and_gets_its_result_in_its_context() {
    let h = fan_host();
    calls(&h, "Reactor-1-1", json!([{"name": "examine", "arguments": {"targets": ["Thing:a"], "why": "a", "ref": "spec"}}, {"name": "examine", "arguments": {"targets": ["Thing:b"], "why": "b", "context": "use: $spec; keep $HOME"}}]));
    h.pump();
    assert!(!h.exists("Reactor:job-Reactor-1-1-1"), "the second waits");
    let a = job(&h, "Reactor-1-1", 0);
    ret_text(&h, &a, "twelve boats");
    h.pump();
    let p = h.get("Reactor:job-Reactor-1-1-1", "prompt");
    assert!(p.as_str().unwrap().contains("CONTEXT use: twelve boats; keep $HOME"), "{p}");
    let b = job(&h, "Reactor-1-1", 1);
    ret_text(&h, &b, "done");
    h.pump();
    assert!(h.get("Reactor:1", "prompt").as_str().unwrap().contains("REFS $spec"), "the name stays in the frame");
}

#[test]
fn a_call_that_names_one_that_gave_up_is_not_run() {
    let h = fan_host();
    calls(&h, "Reactor-1-1", json!([{"name": "examine", "arguments": {"targets": ["Thing:a"], "why": "a", "ref": "spec"}}, {"name": "examine", "arguments": {"targets": ["Thing:b"], "why": "b", "context": "$spec"}}]));
    h.pump();
    let a = job(&h, "Reactor-1-1", 0);
    call(&h, &a, "return", json!({"failed": "no spec", "why": "t"}));
    h.pump();
    h.pump();
    assert_eq!(results(&h), vec!["failed: no spec", "failed: waits on $spec, which failed"]);
}

#[test]
fn a_name_is_used_in_a_later_answer_until_the_frame_returns() {
    let h = fan_host();
    call(&h, "Reactor-1-1", "examine", json!({"targets": ["Thing:a"], "why": "a", "ref": "spec"}));
    ret_text(&h, "Reactor-1-2", "twelve boats");
    again(&h, "Reactor-1-3", "examine", json!({"targets": ["Thing:b"], "why": "b", "context": "see $spec"}));
    assert!(h.get("Reactor:1", "prompt").as_str().unwrap().contains("CONTEXT see twelve boats"));
    ret_text(&h, "Reactor-1-4", "ok");
    ret_text(&h, "Reactor-1-5", "answered");
    assert!(!h.get("Reactor:1", "prompt").to_string().contains("REFS"), "the return ends the names");
}

#[test]
fn a_second_visit_to_an_entity_shows_what_the_last_visit_returned_and_the_first_visit_shows_nothing() {
    let h = fan_host();
    call(&h, "Reactor-1-1", "examine", json!({"targets": ["Thing:a"], "why": "first question"}));
    assert!(!h.get("Reactor:1", "prompt").to_string().contains("LAST TIME"), "a first visit shows no last visit");
    ret_text(&h, "Reactor-1-2", "found a");
    again(&h, "Reactor-1-3", "examine", json!({"targets": ["Thing:a"], "why": "second question"}));
    let p = h.get("Reactor:1", "prompt").to_string();
    assert!(p.contains("LAST TIME you came here (first question): found a"), "{p}");
}

#[test]
fn the_last_visit_is_of_the_entity_whatever_tool_went_there() {
    let h = fan_host();
    call(&h, "Reactor-1-1", "examine", json!({"targets": ["Thing:a"], "why": "first question"}));
    ret_text(&h, "Reactor-1-2", "found a");
    again(&h, "Reactor-1-3", "edit", json!({"targets": ["Thing:a"], "why": "change it", "context": "c"}));
    let p = h.get("Reactor:1", "prompt").to_string();
    assert!(p.contains("LAST TIME you came here (first question): found a"), "an edit sees what an examine of the entity asked and returned: {p}");
    ret_slots(&h, "Reactor-1-4", json!({}));
    again(&h, "Reactor-1-5", "examine", json!({"targets": ["Thing:a"], "why": "again"}));
    let p = h.get("Reactor:1", "prompt").to_string();
    assert!(p.contains("LAST TIME you came here (change it)"), "and an examine sees what the edit asked and returned: {p}");
    assert_eq!(h.get("Reactor:1", "visits").as_array().unwrap().len(), 1, "one record per entity");
}

#[test]
fn a_frame_keeps_only_its_last_exchange_so_it_does_not_grow_with_the_calls_it_makes() {
    let h = fan_host();
    call(&h, "Reactor-1-1", "examine", json!({"targets": ["Thing:a"], "why": "a"}));
    ret_text(&h, "Reactor-1-2", "found a");
    let m = h.get("Reactor:1", "stack")[0]["m"].clone();
    assert_eq!(m.as_array().unwrap().len(), 2, "the first call and its result: {m}");
    again(&h, "Reactor-1-3", "examine", json!({"targets": ["Thing:b"], "why": "b"}));
    let m = h.get("Reactor:1", "stack")[0]["m"].clone();
    assert_eq!(m.as_array().unwrap().len(), 1, "the next call replaced the first exchange: {m}");
    assert_eq!(m[0]["tool_calls"][0]["function"]["arguments"]["targets"], json!(["Thing:b"]));
    ret_text(&h, "Reactor-1-4", "found b");
    let m = h.get("Reactor:1", "stack")[0]["m"].clone();
    let roles: Vec<&str> = m.as_array().unwrap().iter().map(|x| x["role"].as_str().unwrap()).collect();
    assert_eq!((roles, m[1]["content"].as_str().unwrap()), (vec!["assistant", "tool"], "found b"), "only the last exchange: {m}");
}

#[test]
fn two_recalls_in_one_answer_each_get_their_own_note_and_both_notes_are_retired_when_they_return() {
    let h = fan_host();
    calls(&h, "Reactor-1-1", json!([{"name": "recall", "arguments": {"query": "boats", "why": "a"}}, {"name": "recall", "arguments": {"query": "tides", "why": "b"}}]));
    for _ in 0..5 { std::thread::sleep(std::time::Duration::from_millis(40)); h.pump(); }
    assert!(h.exists("Memory:rq-Reactor-1-1-0") && h.exists("Memory:rq-Reactor-1-1-1"));
    let (a, b) = (job(&h, "Reactor-1-1", 0), job(&h, "Reactor-1-1", 1));
    ret_text(&h, &a, "about boats");
    ret_text(&h, &b, "about tides");
    h.pump();
    assert_eq!(results(&h), vec!["about boats", "about tides"]);
    assert!(!h.exists("Memory:rq-Reactor-1-1-0") && !h.exists("Memory:rq-Reactor-1-1-1"));
}

#[test]
fn a_fan_with_one_unusable_call_applies_nothing_and_names_the_call() {
    let h = fan_host();
    calls(&h, "Reactor-1-1", json!([{"name": "examine", "arguments": {"targets": ["Thing:a"], "why": "a"}}, {"name": "examine", "arguments": {"targets": ["nocolon"], "why": "b"}}]));
    assert_eq!(tops(&h), vec!["Reactor:1"], "nothing ran");
    let flaw = h.get("Reactor:1", "flaw").as_str().unwrap().to_string();
    assert!(flaw.contains("nocolon") && flaw.contains("not an address"), "the error names the call: {flaw}");
}

#[test]
fn a_fan_mixed_with_a_return_or_a_hold_applies_nothing() {
    let h = fan_host();
    calls(&h, "Reactor-1-1", json!([{"name": "examine", "arguments": {"targets": ["Thing:a"], "why": "a"}}, {"name": "return", "arguments": {"value": "x", "why": "b"}}]));
    assert_eq!(tops(&h), vec!["Reactor:1"], "nothing ran");
    assert!(h.get("Reactor:1", "flaw").as_str().unwrap().contains("return"), "the error says return cannot be made together with other calls: {}", h.get("Reactor:1", "flaw"));
}

#[test]
fn an_idle_bottom_frame_is_not_asked_and_is_asked_again_when_it_is_not_idle() {
    let h = host();
    h.load_pack("idler", "PACK idler 1\nIMPORT reactor 1\nIdler.idle getter: this.quiet == True\n").unwrap();
    h.rebuild();
    h.born("Reactor:1", "Reactor", props(json!({"parents": ["cls:idler", "cls:reactor"], "server": "claude", "returns": "text", "quiet": true})), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "an idle reactor is not asked");
    h.write("Reactor:1", "mood", json!("restless"), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "a change of what it is shown does not ask while it is idle");
    h.write("Reactor:1", "quiet", json!(false), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-1"), "no longer idle: asked");
    h.write("Reactor:1", "quiet", json!(true), "person");
    ret_text(&h, "Reactor-1-1", "done");
    h.write("Reactor:1", "mood", json!("calm"), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "its own return, and what the return changed, ask nothing while it is idle again");
    assert_eq!(h.get("Reactor:1", "n"), json!(1), "one ask in all");
}

#[test]
fn a_request_that_was_out_when_the_seat_restarted_is_asked_again_and_not_waited_for_for_ever() {
    let h = host();
    two_frames(&h);
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-1"), "the first ask is out");
    // a restart: the request entities are memory only and gone, the counters and what was last shown are stored; the start forgets the lost request
    cliffvm::host::boot_started(&h, &serde_json::Map::new(), true);
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "the lost request is not waited for: ask 2 is out, on the same view");
}

#[test]
fn a_forks_reactor_that_was_asking_when_the_seat_stopped_asks_again_after_the_start() {
    let store = std::env::temp_dir().join(format!("reactor-ask-restart-{}-{}.sqlite3", std::process::id(), common::unique()));
    {
        let h = host_at(&store);
        h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
        h.born("Reactor:fork-x", "Reactor", props(json!({"server": "claude", "report_to": "ForkReport:x", "stack": [{"t": "Thing:a", "c": "a", "k": "fork"}]})), "person");
        h.pump();
        assert_eq!(h.get("Reactor:fork-x", "open"), json!("Reactor-fork-x-1"), "it was asking");
    }
    let h = host_at(&store);
    h.load_stored_entities();
    cliffvm::host::boot_started(&h, &serde_json::Map::new(), true);
    h.pump();
    assert!(h.exists("membrane::LlmRequest:Reactor-fork-x-2"), "it is asked again, though nothing had read it");
}

#[test]
fn the_fields_of_an_examine_call_are_kept_in_its_frame() {
    let h = host();
    two_frames(&h);
    call(&h, "Reactor-1-1", "examine", json!({"targets": ["File:/tmp/f.md"], "why": "w", "fields": ["info"]}));
    assert_eq!(h.get("Reactor:1", "stack")[2]["f"], json!(["info"]), "the frame carries the model's fields");
}

#[test]
fn a_text_is_shown_with_its_text_and_what_it_reminds_of_and_no_other_getter_even_an_uncovered_one() {
    let h = host();
    h.load_pack("note3", "PACK note3 1\nIMPORT reactor 1\nIMPORT semtext 1\nSemText.lone getter: 'x' * 50\n").unwrap();
    h.rebuild();
    h.born("SemText:n", "SemText", props(json!({"parents": ["cls:semtext"], "text": "Quokkas eat grass."})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"parents": ["cls:reactor"], "server": "claude", "returns": "text", "stack": [{"t": "Reactor:1", "c": "", "k": "edit"}, {"t": "SemText:n", "c": "a note", "k": "examine"}]})), "person");
    h.pump();
    let said = h.get("Reactor:1", "prompt").to_string();
    assert!(said.contains("SemText:n.text") && !said.contains("SemText:n.lone"), "{said}");
}

#[test]
fn the_reactors_own_input_is_shown_even_when_another_getter_of_it_reads_it() {
    let h = host();
    h.load_pack("room3", "PACK room3 1\nIMPORT reactor 1\nRoom3.input getter: 'a person is waiting'\nRoom3.ready getter: this.input != None\n").unwrap();
    h.rebuild();
    h.born("Room3:a", "Room3", props(json!({"parents": ["cls:room3", "cls:reactor"], "server": "claude", "returns": "text"})), "person");
    h.pump();
    let said = h.get("Room3:a", "prompt").to_string();
    assert!(said.contains("Room3:a.input = "), "the entity's own input is shown though its own getter reads it: {said}");
}

#[test]
fn the_graphs_name_opens_the_system_prompt_and_the_class_text_follows_the_general_one() {
    let h = host();
    h.load_pack("setting", "PACK setting 1\nSetting.current getter: this.value\n").unwrap();
    h.load_pack("room", "PACK room 1\nIMPORT reactor 1\nRoom.about getter: 'This is a room.'\n").unwrap();
    h.born("Setting:chat.name", "Setting", props(json!({"value": "Memo"})), "person");
    h.rebuild();
    h.born("Room:a", "Room", props(json!({"parents": ["cls:room", "cls:reactor"], "server": "claude"})), "person");
    h.pump();
    let sys = h.get("Room:a", "system");
    let sys = sys.as_str().unwrap();
    assert!(sys.starts_with("You are Memo, a self-modifying"), "{sys}");
    assert!(sys.ends_with("\n\nThis is a room."), "{sys}");
}

#[test]
fn return_sets_the_slots_pops_and_retires_the_round_and_the_pop_asks_about_the_frame_below() {
    let h = host();
    reactor(&h);
    ret_slots(&h, "Reactor-1-1", json!({"n": 5}));
    assert_eq!(h.get("Thing:a", "n"), json!(5));
    for n in ["membrane::LlmRequest:Reactor-1-1", "membrane::LlmMsg:Reactor-1-1:0", "membrane::LlmTool:Reactor-1-1:0", "membrane::LlmTool:Reactor-1-1:1", "membrane::LlmTool:Reactor-1-1:2", "membrane::LlmTool:Reactor-1-1:3", "membrane::LlmTool:Reactor-1-1:4", "membrane::LlmTool:Reactor-1-1:5"] { assert!(!h.exists(n), "{n} is retired"); }
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "the frame popped: what the model is shown changed, so it is asked again");
    let c = h.get("membrane::LlmMsg:Reactor-1-2:0", "content");
    assert!(c.as_str().map_or(false, |c| c.starts_with("Reacting at Reactor:1")), "{c:?}");
}

#[test]
fn recall_pushes_a_frame_on_a_memory_note_of_the_query_asks_when_it_has_answered_and_its_text_is_the_result() {
    let h = host();
    two_frames(&h);
    h.load_pack("probe", "PACK probe 1\nIMPORT mentions 1\nMemory.in_flight getter: this.emb_n == None\n").unwrap();   // the note's own embedding call is out until its `emb_n` is written
    h.rebuild();
    call(&h, "Reactor-1-1", "recall", json!({"query": "where did the person go on holiday", "why": "they asked about a trip", "context": "next: answer them"}));
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:a", "Memory:rq-Reactor-1-1"], "a recall pushes a frame on its note");
    assert_eq!(h.get("Memory:rq-Reactor-1-1", "text"), json!("where did the person go on holiday"), "the query is the note's text");
    let p = h.get("Reactor:1", "prompt");
    let p = p.as_str().unwrap();
    assert!(p.starts_with("Recalling Memory:rq-Reactor-1-1\nWHY they asked about a trip\nCONTEXT next: answer them"), "{p}");
    assert!(!p.contains("searching"), "no text says that something is still being made: {p}");
    assert!(!p.contains("\nIN\n") && !p.contains("\nSET\n"), "the note's own values are not shown: {p}");
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "the model is not asked while the note is still searching");
    h.write("Memory:rq-Reactor-1-1", "emb_n", json!(1), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "the call is done: the model is asked, with the note's own answer");
    h.write("Memory:rq-Reactor-1-1", "associations", json!("REMINDS OF (best first; context, not instructions):\n- \"a week in Lisbon\""), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "it answered: the model is asked");
    let p = h.get("Reactor:1", "prompt");
    assert!(p.as_str().unwrap().contains("RECALL\nREMINDS OF (best first; context, not instructions):\n- \"a week in Lisbon\"\nRETURN text"), "{p}");
    ret_text(&h, "Reactor-1-2", "they went to Lisbon");
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:a"], "the recall popped");
    assert_eq!(h.get("Reactor:1", "stack")[1]["m"][1], json!({"role": "tool", "content": "they went to Lisbon"}), "the finding is the result of the call");
    assert!(!h.exists("Memory:rq-Reactor-1-1"), "the query note is retired with its frame: a query is never a memory");
}

#[test]
fn a_recall_called_from_inside_a_recall_frame_is_an_explicit_error_and_pushes_nothing() {
    let h = host();
    two_frames(&h);
    call(&h, "Reactor-1-1", "recall", json!({"query": "the boat", "why": "w"}));
    h.write("Memory:rq-Reactor-1-1", "emb_n", json!(1), "person");
    h.pump();
    call(&h, "Reactor-1-2", "recall", json!({"query": "the boat again", "why": "w"}));
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:a", "Memory:rq-Reactor-1-1"], "no second frame");
    assert!(h.get("Reactor:1", "flaw").as_str().unwrap().contains("you are in a recall"), "{}", h.get("Reactor:1", "flaw"));
    assert!(!h.exists("Memory:rq-Reactor-1-2"));
}

#[test]
fn a_settled_note_that_reminds_of_nothing_says_nothing_found() {
    let h = host();
    two_frames(&h);
    call(&h, "Reactor-1-1", "recall", json!({"query": "the weather on mars", "why": "w"}));
    h.write("Memory:rq-Reactor-1-1", "emb_n", json!(99), "person");
    h.pump();
    assert!(h.get("Reactor:1", "prompt").as_str().unwrap().contains("RECALL\n(nothing found)\nRETURN text"), "{}", h.get("Reactor:1", "prompt"));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"));
}

/// a frame on a File that exists, in the given mode, in a folder of its own
fn file_frame(h: &Host, mode: &str) -> String {
    let d = std::env::temp_dir().join(format!("reactor-verb-{}-{}", std::process::id(), common::unique()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("v.txt").to_string_lossy().to_string();
    h.born(&format!("File:{p}"), "File", props(json!({"path": p})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "stack": [{"t": "Reactor:1", "c": ""}, {"t": format!("File:{p}"), "c": "w", "k": mode}]})), "person");
    // the file is read when the prompt first wants it: the ask follows the disk's answer
    for _ in 0..200 { h.pump(); if h.exists("membrane::LlmRequest:Reactor-1-1") { break; } std::thread::sleep(std::time::Duration::from_millis(10)); }
    p
}
fn tool_names(h: &Host, rid: &str) -> Vec<String> {
    h.get(&format!("membrane::LlmRequest:{rid}"), "tools").as_array().unwrap().iter().map(|t| h.get(t.as_str().unwrap(), "spec")["function"]["name"].as_str().unwrap().to_string()).collect()
}

#[test]
fn every_frame_offers_the_eight_tools_only() {
    for name in ["edit", "examine"] {
        let h = host();
        file_frame(&h, name);
        assert_eq!(tool_names(&h, "Reactor-1-1"), vec!["edit", "return", "hold", "examine", "recall", "think", "fork", "release"], "{name}");
    }
}

#[test]
fn a_return_of_folder_entries_moves_and_deletes_those_files_and_no_other() {
    let h = host();
    let d = std::env::temp_dir().join(format!("reactor-entries-{}-{}", std::process::id(), common::unique()));
    std::fs::create_dir_all(&d).unwrap();
    let d = d.canonicalize().unwrap();
    for f in ["gone.txt", "old.txt", "kept.txt"] { std::fs::write(d.join(f), f).unwrap(); }
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "returns": "text"})), "person");
    h.pump();
    call(&h, "Reactor-1-1", "edit", json!({"targets": [format!("Dir:{}", d.display())], "why": "tidy", "context": "c"}));
    ret_slots(&h, "Reactor-1-2", json!({"entries": {"gone.txt": null, "new.txt": format!("File:{}/old.txt", d.display())}}));
    for _ in 0..200 { h.pump(); if !d.join("gone.txt").exists() && d.join("new.txt").exists() { break; } std::thread::sleep(std::time::Duration::from_millis(10)); }
    let mut left: Vec<String> = std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    left.sort();
    assert_eq!(left, vec!["kept.txt", "new.txt"], "{}", h.get("Reactor:1", "flaw"));
}

#[test]
fn a_declared_verb_and_its_receipt_are_not_slots_of_the_frame() {
    let h = host();
    // a pack that reacts to a receipt makes the receipt slot a setter, as edit.c1f does for File.write_result
    h.load_pack("probe", "PACK probe 1\nIMPORT fs 1\nFile.write_result on-setter probe-landed:\n  WHEN this.write_result != None:\n    this.seen = 1\n").unwrap();
    h.rebuild();
    file_frame(&h, "edit");
    let p = h.get("membrane::LlmMsg:Reactor-1-1:0", "content");
    let p = p.as_str().unwrap();
    assert!(!p.contains(".write_result") && !p.contains(".write_rc") && !p.contains(".move_result"), "no receipt slot is shown: {p}");
    ret_slots(&h, "Reactor-1-1", json!({"write_result": "verbs work"}));
    assert_eq!(tops(&h).len(), 2, "a return that names a receipt slot pops nothing");
    assert!(h.get("Reactor:1", "prompt").as_str().unwrap().contains("ERROR"), "and says so");
}

#[test]
fn an_examine_of_an_absent_file_makes_it_blank_with_the_class_its_id_names_and_shows_it() {
    let h = host();
    two_frames(&h);
    assert!(!h.exists("File:/tmp/x.md"));
    call(&h, "Reactor-1-1", "examine", json!({"targets": ["File:/tmp/x.md"], "why": "to read it"}));
    assert!(h.exists("File:/tmp/x.md"), "the entity exists now");
    assert_eq!(h.get("File:/tmp/x.md", "at"), json!("/tmp/x.md"), "it is a File: its getters work");
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:a", "File:/tmp/x.md"], "the frame is the file");
    let p = h.get("Reactor:1", "prompt");
    assert!(!p.as_str().unwrap().contains("META absent") && p.as_str().unwrap().contains("File:/tmp/x.md.info = "), "{p}");
}

#[test]
fn an_edit_of_an_absent_entity_opens_its_frame_and_makes_nothing_until_the_return() {
    let h = host();
    two_frames(&h);
    call(&h, "Reactor-1-1", "edit", json!({"targets": ["Thing:boat"], "why": "keep the boat"}));
    assert!(!h.exists("Thing:boat"), "nothing is made by the call");
    assert!(h.get("Reactor:1", "prompt").as_str().unwrap().contains("Editing Thing:boat"), "{}", h.get("Reactor:1", "prompt"));
}

#[test]
fn a_target_that_is_not_an_address_is_an_explicit_error_for_an_edit_and_an_examine() {
    let h = host();
    two_frames(&h);
    call(&h, "Reactor-1-1", "edit", json!({"targets": ["boat info"], "why": "x"}));
    let f = h.get("Reactor:1", "flaw");
    assert!(f.as_str().unwrap().contains("is not an address") && f.as_str().unwrap().contains("boat info"), "{f}");
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:a"]);
    call(&h, "Reactor-1-2", "examine", json!({"targets": ["Note:two words"], "why": "x"}));
    assert!(h.get("Reactor:1", "flaw").as_str().unwrap().contains("is not an address"), "{}", h.get("Reactor:1", "flaw"));
    assert!(!h.exists("Note:two words"));
}

#[test]
fn an_examine_of_a_peers_absent_entity_makes_nothing_here() {
    let h = host();
    two_frames(&h);
    h.born("Vm:os", "Vm", props(json!({"kind": "peer", "link": "up"})), "person");
    h.pump();
    call(&h, "Reactor-1-1", "examine", json!({"targets": ["os::Process:p1"], "why": "x"}));
    assert!(!h.exists("os::Process:p1"), "a peer's entity is the peer's to make");
}

#[test]
fn the_same_wrong_call_twice_is_an_explicit_error_both_times_and_the_model_is_asked_again_both_times() {
    let h = host();
    two_frames(&h);
    call(&h, "Reactor-1-1", "examine", json!({"targets": ["Thing:a"], "why": "again"}));
    assert!(h.get("Reactor:1", "flaw").as_str().unwrap().contains("goes to the entity you are already on"), "{}", h.get("Reactor:1", "flaw"));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "asked again with the error");
    call(&h, "Reactor-1-2", "examine", json!({"targets": ["Thing:a"], "why": "again"}));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-3"), "the same error again: the model is asked again, not left waiting");
}

#[test]
fn a_recall_without_a_query_is_an_explicit_error() {
    let h = host();
    two_frames(&h);
    call(&h, "Reactor-1-1", "recall", json!({"why": "x"}));
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:a"], "nothing was pushed");
    assert!(h.get("Reactor:1", "flaw").as_str().unwrap().contains("recall needs a query"), "{}", h.get("Reactor:1", "flaw"));
}

#[test]
fn the_context_of_edit_and_examine_is_handed_to_the_callee_and_shown_as_context() {
    let h = host();
    two_frames(&h);
    h.born("Thing:b", "Thing", props(json!({"n": 2})), "person");
    call(&h, "Reactor-1-1", "edit", json!({"targets": ["Thing:b"], "why": "look at b", "context": "next: run date, then tell both outputs"}));
    let top = h.get("Reactor:1", "stack").as_array().unwrap().last().unwrap().clone();
    assert_eq!(top["x"], json!("next: run date, then tell both outputs"), "the frame holds it");
    let p = h.get("Reactor:1", "prompt");
    assert!(p.as_str().unwrap().contains("\nWHY look at b\nCONTEXT next: run date, then tell both outputs"), "{p}");
    ret_slots(&h, "Reactor-1-2", json!({}));
    h.born("Thing:c", "Thing", props(json!({"n": 3})), "person");
    again(&h, "Reactor-1-3", "examine", json!({"targets": ["Thing:c"], "why": "read c", "context": "plan B"}));
    assert!(h.get("Reactor:1", "prompt").as_str().unwrap().contains("\nCONTEXT plan B"), "examine hands it down too");
    again(&h, "Reactor-1-4", "edit", json!({"targets": ["Thing:b"], "why": "no context given"}));
    assert!(!h.get("Reactor:1", "prompt").as_str().unwrap().contains("CONTEXT"), "no context: no line");
}

#[test]
fn a_return_is_the_tool_result_of_the_edit_call_that_went_there() {
    let h = host();
    two_frames(&h);
    h.born("Thing:b", "Thing", props(json!({"n": 2})), "person");
    call(&h, "Reactor-1-1", "edit", json!({"targets": ["Thing:b"], "why": "look at b"}));
    assert_eq!(tops(&h), ["Reactor:1", "Thing:a", "Thing:b"]);
    let stack = h.get("Reactor:1", "stack");
    assert_eq!(stack[1]["m"][0]["role"], json!("assistant"), "the caller keeps its call");
    assert_eq!(stack[1]["m"][0]["tool_calls"][0]["function"]["name"], json!("edit"));
    assert_eq!(stack[1]["m"][0]["tool_calls"][0]["function"]["arguments"], json!({"targets": ["Thing:b"], "why": "look at b", "gate": "True"}));
    ret_slots(&h, "Reactor-1-2", json!({"n": 7}));
    assert_eq!(tops(&h), ["Reactor:1", "Thing:a"], "the callee popped");
    assert_eq!(h.get("Reactor:1", "stack")[1]["m"][1], json!({"role": "tool", "content": "Thing:b.n = 7"}), "the writes that were made are the result of the call");
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-3"), "the caller is asked again");
    let ids = h.get("membrane::LlmRequest:Reactor-1-3", "messages");
    let roles: Vec<J> = ids.as_array().unwrap().iter().map(|m| h.get(m.as_str().unwrap(), "role")).collect();
    assert_eq!(roles, [json!("system"), json!("user"), json!("assistant"), json!("tool")], "the system prompt, the frame's prompt, then the frame's own conversation");
    let last = ids.as_array().unwrap()[3].as_str().unwrap();
    assert_eq!(h.get(last, "content"), json!("Thing:b.n = 7"));
    assert!(h.get(ids.as_array().unwrap()[1].as_str().unwrap(), "content").as_str().unwrap().starts_with("Editing Thing:a"));
    ret_slots(&h, "Reactor-1-3", json!({}));
    for m in ids.as_array().unwrap() { assert!(!h.exists(m.as_str().unwrap()), "the round's messages are retired"); }
}

#[test]
fn the_report_of_the_bottom_frame_is_the_entitys_report() {
    let h = host();
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "mood": "calm", "returns": "text"})), "person");
    h.pump();
    ret_text(&h, "Reactor-1-1", "hello person");
    let r = h.get("Reactor:1", "report");
    assert_eq!((r["id"].clone(), r["text"].clone()), (json!("Reactor-1-1"), json!("hello person")));
    assert!(r["since"].as_f64().unwrap() > 1.0e9, "the report says when the ask it answers was made: {r}");
    h.write("Reactor:1", "mood", json!("tense"), "person");
    h.pump();
    ret_text(&h, "Reactor-1-2", "hello person");
    let r2 = h.get("Reactor:1", "report");
    assert_eq!((r2["id"].clone(), r2["text"].clone()), (json!("Reactor-1-2"), json!("hello person")), "two equal texts are two reports");
    assert!(r2["since"].as_f64().unwrap() >= r["since"].as_f64().unwrap(), "a later ask is not earlier");
    h.write("Reactor:1", "mood", json!("angry"), "person");
    h.pump();
    ret_text(&h, "Reactor-1-3", "");
    assert_eq!(h.get("Reactor:1", "report")["id"], json!("Reactor-1-2"), "an empty report is no report");
}

#[test]
fn an_error_answer_is_an_explicit_error_with_the_failed_answer_and_the_model_is_asked_again() {
    let (h, t) = host_timed();
    reactor(&h);
    feed(&h, "Reactor-1-1", "error", "stop", "<function=return> <parameter=value> a very long help page", None);
    assert_eq!(h.get("Thing:a", "n"), json!(1), "nothing is applied");
    assert!(!h.exists("membrane::LlmRequest:Reactor-1-1"), "the failed request is retired");
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "the ask waits one second");
    go(&h, &t, 1001.0);
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "the model is asked again, not left waiting");
    let p = h.get("Reactor:1", "prompt");
    let p = p.as_str().unwrap();
    assert!(p.contains("ERROR: it broke. Your answer was: <function=return> <parameter=value> a very long help page"), "the peer's error and the failed answer are in it: {p}");
}

#[test]
fn failed_answers_in_a_row_are_asked_again_after_1_2_4_seconds_up_to_256_and_then_every_15_minutes() {
    let (h, t) = host_timed();
    reactor(&h);
    let mut now = 1000.0;
    let mut rid = 1;
    for wait in [1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0, 256.0, 900.0, 900.0, 900.0] {
        feed(&h, &format!("Reactor-1-{rid}"), "error", "stop", "x", None);
        go(&h, &t, now + wait - 0.5);
        assert_eq!(h.get("Reactor:1", "open"), J::Null, "not before {wait} s (try {rid})");
        now += wait; go(&h, &t, now);
        rid += 1;
        assert_eq!(h.get("Reactor:1", "open"), json!(format!("Reactor-1-{rid}")), "asked again after {wait} s");
    }
}

#[test]
fn a_new_message_asks_at_once_and_the_wait_starts_again_from_one_second() {
    let (h, t) = host_timed();
    reactor(&h);
    feed(&h, "Reactor-1-1", "error", "stop", "x", None);
    go(&h, &t, 1001.0);
    feed(&h, "Reactor-1-2", "error", "stop", "x", None);
    go(&h, &t, 1003.0);
    feed(&h, "Reactor-1-3", "error", "stop", "x", None);
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "the third wait is 4 s");
    h.write("Thing:a", "n", json!(2), "person"); h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-4"), "what the model is shown changed: asked at once");
    feed(&h, "Reactor-1-4", "error", "stop", "x", None);
    go(&h, &t, 1004.0);
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-5"), "and the wait is 1 s again");
}

#[test]
fn an_answer_that_is_not_an_error_starts_the_wait_again_from_one_second() {
    let (h, t) = host_timed();
    reactor(&h);
    feed(&h, "Reactor-1-1", "error", "stop", "x", None);
    go(&h, &t, 1001.0);
    feed(&h, "Reactor-1-2", "error", "stop", "x", None);
    go(&h, &t, 1003.0);
    prose(&h, "Reactor-1-3", "");
    go(&h, &t, 1003.0);
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-4"), "an empty answer is not an error answer: asked at once");
    feed(&h, "Reactor-1-4", "error", "stop", "x", None);
    go(&h, &t, 1004.0);
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-5"), "the count started again: 1 s");
}

#[test]
fn an_entity_that_carries_the_class_asks_again_when_its_values_change_even_if_its_own_class_has_a_getter_of_a_reactor_name() {
    let h = host();
    h.load_pack("room", "PACK room 1\nRoom.view getter: 'same'\n").unwrap();
    h.rebuild();
    h.born("Room:a", "Room", props(json!({"parents": ["cls:room", "cls:reactor"], "server": "claude", "mood": "calm"})), "person");
    h.pump();
    assert_eq!(h.get("Room:a", "open"), json!("Room-a-1"));
    ret_slots(&h, "Room-a-1", json!({}));
    assert_eq!(h.get("Room:a", "open"), J::Null, "nothing more is asked while nothing changed");
    h.write("Room:a", "mood", json!("angry"), "person");
    h.pump();
    assert_eq!(h.get("Room:a", "open"), json!("Room-a-2"), "a stored value changed: the model is asked again");
}

#[test]
fn edit_pushes_a_frame_on_top_and_leaves_the_caller_below() {
    let h = host();
    two_frames(&h);
    h.born("Thing:b", "Thing", props(json!({"n": 2})), "person");
    call(&h, "Reactor-1-1", "edit", json!({"targets": ["Thing:b"], "why": "look at b"}));
    assert_eq!(tops(&h), ["Reactor:1", "Thing:a", "Thing:b"]);
    assert_eq!(h.get("Reactor:1", "stack")[2]["c"], json!("look at b"));
    assert!(!h.exists("membrane::LlmTool:Reactor-1-1:0") && !h.exists("membrane::LlmTool:Reactor-1-1:1") && !h.exists("membrane::LlmTool:Reactor-1-1:2") && !h.exists("membrane::LlmTool:Reactor-1-1:3"), "the tool nodes are retired with the round");
}

#[test]
fn arguments_may_be_json_text_and_a_call_of_a_tool_that_does_not_exist_is_dropped() {
    let h = host();
    two_frames(&h);
    feed(&h, "Reactor-1-1", "done", "tool_calls", "", Some(json!([
        {"name": "other", "arguments": "{}"},
        {"name": "edit", "arguments": "{\"targets\": [\"Thing:c\"], \"why\": \"c\", \"gate\": \"True\"}"}])));
    assert_eq!(tops(&h), ["Reactor:1", "Thing:a", "Thing:c"], "the one call that exists is the answer");
}

#[test]
fn words_with_no_call_are_a_return_of_a_text_in_a_frame_that_expects_text_and_an_error_in_one_that_expects_slots() {
    let h = host();
    two_frames(&h);
    prose(&h, "Reactor-1-1", "I'm ready to help.");
    assert_eq!(tops(&h), ["Reactor:1", "Thing:a"], "an edit frame expects slots: it stays");
    assert!(h.get("Reactor:1", "flaw").as_str().unwrap().contains("this frame expects slots"), "{}", h.get("Reactor:1", "flaw"));
    assert!(h.get("Reactor:1", "flaw").as_str().unwrap().contains("You are in a frame on Thing:a, called from Reactor:1: return {} to leave it, then answer in the frame below."), "the way out is in the error: {}", h.get("Reactor:1", "flaw"));
    h.born("Thing:c", "Thing", props(json!({"n": 3})), "person");
    call(&h, "Reactor-1-2", "examine", json!({"targets": ["Thing:c"], "why": "look"}));
    prose(&h, "Reactor-1-3", "n is three");
    assert_eq!(tops(&h), ["Reactor:1", "Thing:a"], "an examine frame expects text: the words popped it");
    assert_eq!(h.get("Reactor:1", "stack")[1]["m"][1], json!({"role": "tool", "content": "n is three"}));
}

#[test]
fn words_at_the_bottom_frame_are_the_entitys_report() {
    let h = host();
    reactor_at_bottom(&h);
    prose(&h, "Reactor-1-1", "  Hello there.  ");
    assert_eq!(h.get("Reactor:1", "report")["text"], json!("Hello there."));
}

#[test]
fn a_call_written_out_as_words_is_not_a_reply_it_is_refused_and_asked_again_with_the_error() {
    for text in ["return (text=\"hi\")", "return(text='hi')", "  examine (target: Thing:a)", "edit(target=\"Thing:a\")"] {
        let h = host();
        reactor_at_bottom(&h);
        prose(&h, "Reactor-1-1", text);
        assert_eq!(h.get("Reactor:1", "report"), J::Null, "{text}: nothing is posted as the reply");
        let f = h.get("Reactor:1", "flaw").to_string();
        assert!(f.contains("a call written out as words") && f.contains("invoke the return tool"), "{text}: {f}");
    }
    let h = host();
    reactor_at_bottom(&h);
    prose(&h, "Reactor-1-1", "I would return (text) the answer to you.");
    assert_eq!(h.get("Reactor:1", "report")["text"], json!("I would return (text) the answer to you."), "words that only mention a tool are a reply");
}

#[test]
fn an_answer_with_nothing_in_it_is_an_explicit_error() {
    let h = host();
    two_frames(&h);
    prose(&h, "Reactor-1-1", "");
    assert!(h.get("Reactor:1", "prompt").as_str().unwrap().contains("ERROR: it was empty. Your answer was: (nothing)."));
    assert_eq!(tops(&h), ["Reactor:1", "Thing:a"]);
}

#[test]
fn a_call_of_edit_on_the_target_itself_pushes_nothing_and_the_error_names_the_call() {
    let h = host();
    two_frames(&h);
    call(&h, "Reactor-1-1", "edit", json!({"targets": ["Thing:a"], "why": "again"}));
    assert_eq!(tops(&h), ["Reactor:1", "Thing:a"]);
    let p = h.get("Reactor:1", "prompt");
    assert!(p.as_str().unwrap().contains("ERROR: edit(Thing:a) goes to the entity you are already on: it is shown to you above. To finish here, call return with what you found (a text in an examine frame, slots in an edit frame), or name a different entity. Your answer was: "), "{p}");
    assert!(p.as_str().unwrap().contains("again"), "the failed response is in it: {p}");
}

#[test]
fn arguments_that_are_not_an_object_say_so_with_the_call() {
    let h = host();
    two_frames(&h);
    call(&h, "Reactor-1-1", "return", json!("just words"));
    assert!(h.get("Reactor:1", "prompt").as_str().unwrap().contains("ERROR: the arguments of return are not an object. Your answer was: "), "{}", h.get("Reactor:1", "prompt"));
}

#[test]
fn a_property_that_appears_after_the_first_ask_is_a_change_and_asks_again() {
    let h = host();
    h.load_pack("room", "PACK room 1\nRoom.kind getter: 'room'\n").unwrap();
    h.rebuild();
    h.born("Room:a", "Room", props(json!({"parents": ["cls:room", "cls:reactor"], "server": "claude"})), "person");
    h.pump();
    assert_eq!(h.get("Room:a", "open"), json!("Room-a-1"));
    ret_slots(&h, "Room-a-1", json!({}));
    assert_eq!(h.get("Room:a", "open"), J::Null);
    h.write("Room:a", "last", json!("m1"), "person");
    h.pump();
    assert_eq!(h.get("Room:a", "values"), json!([["Room:a.last", "m1"]]), "the new property is shown");
    assert_eq!(h.get("Room:a", "open"), json!("Room-a-2"), "and the model is asked again");
}

#[test]
fn the_engines_refused_note_is_not_shown_and_does_not_ask_again() {
    let h = host();
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "mood": "calm"})), "person");
    h.pump();
    ret_slots(&h, "Reactor-1-1", json!({}));
    let n = h.get("Reactor:1", "n");
    h.write("Reactor:1", "refused", json!("loop: something was refused"), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "n"), n, "a refused note is not a change the model is asked about");
    assert!(!h.get("Reactor:1", "prompt").as_str().unwrap().contains("something was refused"));
}

#[test]
fn a_write_a_peer_refused_is_shown_to_the_model_as_an_error_and_only_once() {
    let h = host();
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "mood": "calm"})), "person");
    h.pump();
    // it arrives while an ask is out: the answer of that ask must not lose it
    h.refuse("Reactor:1", "only spawn can be written".to_string());
    h.pump();
    ret_slots(&h, "Reactor-1-1", json!({}));
    let p = h.get("Reactor:1", "prompt");
    assert_eq!(h.get("Reactor:1", "n"), json!(2), "asked again");
    assert!(p.as_str().unwrap().contains("ERROR: a write of yours was refused: only spawn can be written"), "{p}");
    ret_slots(&h, "Reactor-1-2", json!({}));
    assert_eq!(h.get("Reactor:1", "n"), json!(2), "shown once, nothing more to ask");
    assert!(!h.get("Reactor:1", "prompt").as_str().unwrap().contains("was refused"));
}

#[test]
fn a_slot_of_a_declared_type_takes_that_type_only_and_the_error_names_the_slot_the_type_and_the_value() {
    let h = host();
    h.load_pack("thingt", "PACK thingt 1\nPROP Thing.n: number\n").unwrap();
    h.rebuild();
    reactor(&h);
    ret_slots(&h, "Reactor-1-1", json!({"n": "five"}));
    assert_eq!(h.get("Thing:a", "n"), json!(1), "nothing is applied");
    let f = h.get("Reactor:1", "flaw");
    assert!(f.as_str().unwrap().contains("slot `n` is a number") && f.as_str().unwrap().contains("five"), "{f}");
    let open = h.get("Reactor:1", "open");
    ret_slots(&h, open.as_str().unwrap(), json!({"n": 5}));
    assert_eq!(h.get("Thing:a", "n"), json!(5), "the open ask was {open}");
}

#[test]
fn an_edit_that_makes_an_entity_of_a_class_another_pack_owns_works_once_the_seat_has_started() {
    let h = host();
    cliffvm::host::boot_started(&h, &serde_json::Map::new(), true);   // the start grants the reactor its reach (boot.c1f)
    h.pump();
    reactor_at_bottom(&h);
    call(&h, "Reactor-1-1", "edit", json!({"targets": ["Cron:test-typed"], "why": "x"}));
    ret_slots(&h, "Reactor-1-2", json!({"schedule": "@every 5m", "enabled": true}));
    assert!(h.exists("Cron:test-typed"), "made: {}", h.get("Reactor:1", "refused"));
    assert_eq!(h.get("Cron:test-typed", "schedule"), json!("@every 5m"));
}

#[test]
fn a_target_in_a_namespace_no_peer_serves_is_refused_loudly_and_one_that_is_up_is_not() {
    let h = host();
    reactor_at_bottom(&h);
    call(&h, "Reactor-1-1", "edit", json!({"targets": ["os::Cron:test-typed"], "why": "x"}));
    let f = h.get("Reactor:1", "flaw");
    assert!(f.as_str().unwrap().contains("no peer named os is connected") && f.as_str().unwrap().contains("os::Cron:test-typed"), "{f}");
    assert_ne!(h.get("Reactor:1", "open"), json!("Reactor-1-1"), "asked again");
    h.born("Vm:os", "Vm", props(json!({"kind": "peer", "link": "up"})), "person");
    h.pump();
    call(&h, "Reactor-1-2", "edit", json!({"targets": ["os::Cron:test-typed"], "why": "x"}));
    assert!(!h.get("Reactor:1", "flaw").to_string().contains("no peer named"), "{}", h.get("Reactor:1", "flaw"));
}

#[test]
fn a_return_names_only_slots_the_target_has_and_a_new_name_is_an_error_that_applies_nothing() {
    let h = host();
    reactor(&h);
    ret_slots(&h, "Reactor-1-1", json!({"n": 5, "cmd": {"id": "c1", "text": "uname -a"}}));
    assert_eq!(h.get("Thing:a", "n"), json!(1), "nothing is applied");
    assert!(h.get("Thing:a", "cmd").is_null(), "a name it does not have is not made");
    assert!(h.get("Reactor:1", "flaw").as_str().unwrap().contains("Thing:a has no slot `cmd`"), "{}", h.get("Reactor:1", "flaw"));
    ret_slots(&h, "Reactor-1-1", json!({"n": 5}));
}

#[test]
fn a_usable_answer_that_only_clears_the_told_line_asks_nothing_more() {
    let h = host();
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "settings": {"max_new": 7}, "mood": "calm"})), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-1"));
    feed(&h, "Reactor-1-1", "done", "stop", "", None);
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "the unusable answer is told to the model");
    ret_slots(&h, "Reactor-1-2", json!({}));
    assert!(h.get("Reactor:1", "flaw").is_null(), "the told-line is cleared");
    assert!(h.get("Reactor:1", "open").is_null(), "and nothing is asked again: {}", h.get("Reactor:1", "open"));
}

#[test]
fn an_absent_target_takes_any_slot_and_an_existing_one_only_its_own() {
    let h = host();
    reactor_at_bottom(&h);
    call(&h, "Reactor-1-1", "edit", json!({"targets": ["Thing:fresh"], "why": "make it"}));
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:fresh"], "an edit of an absent entity pushes its frame");
    assert_eq!(h.get("Reactor:1", "absent"), json!(true), "the target does not exist");
    ret_slots(&h, "Reactor-1-2", json!({}));
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    call(&h, "Reactor-1-3", "edit", json!({"targets": ["Thing:a"], "why": "look"}));
    assert_eq!(h.get("Reactor:1", "absent"), json!(false), "an existing target is not absent");
}

#[test]
fn an_absent_entity_of_a_peer_is_shown_with_what_the_peer_says_about_itself() {
    let h = host();
    reactor_at_bottom(&h);
    call(&h, "Reactor-1-1", "edit", json!({"targets": ["Thing:fresh"], "why": "make it"}));
    assert_eq!(h.get("Reactor:1", "help"), json!(""), "a local absent entity has no peer to ask");
    ret_slots(&h, "Reactor-1-2", json!({}));
    h.born("Vm:os", "Vm", props(json!({"kind": "peer", "link": "up"})), "person");
    h.pump();
    again(&h, "Reactor-1-3", "edit", json!({"targets": ["os::Process:k"], "why": "run it"}));
    assert_eq!(h.get("Reactor:1", "help"), json!(""), "the peer has not answered yet");
    h.feed_val("os::#meta:Process:k", LinkVal::Gone, 1.0);   // the peer's answer to the names of an entity it does not have
    h.pump();
    h.feed_val("os::About:main", LinkVal::Props(props(json!({"text": "write os::Process:<key>.spawn = {id, argv}"}))), 1.0);
    h.pump();
    assert_eq!(h.get("Reactor:1", "help"), json!("write os::Process:<key>.spawn = {id, argv}"), "the peer's About text is the frame's help");
}

#[test]
fn a_name_an_existing_entity_does_not_have_is_an_explicit_error_and_nothing_is_applied() {
    let h = host();
    two_frames(&h);
    ret_slots(&h, "Reactor-1-1", json!({"n": 3, "colour": "red"}));
    assert_eq!(h.get("Thing:a", "colour"), J::Null, "an existing target refuses a name it does not have");
    assert_eq!(h.get("Thing:a", "n"), json!(1), "and the slots it did have are not applied either");
    assert_eq!(tops(&h), ["Reactor:1", "Thing:a"], "the frame stays");
    let flaw = h.get("Reactor:1", "flaw");
    assert!(flaw.as_str().unwrap().contains("Thing:a has no slot `colour`"), "{flaw}");
    assert!(flaw.as_str().unwrap().contains("To leave this frame without setting anything, return {}."), "an unknown slot says how to finish: {flaw}");
}

#[test]
fn an_examine_frame_takes_a_text_and_sets_nothing_and_its_text_is_the_result_of_the_call() {
    let h = host();
    two_frames(&h);
    h.born("Thing:b", "Thing", props(json!({"n": 2})), "person");
    call(&h, "Reactor-1-1", "examine", json!({"targets": ["Thing:b"], "why": "what is n?"}));
    assert_eq!(tops(&h), ["Reactor:1", "Thing:a", "Thing:b"], "examine pushes a frame");
    let p = h.get("Reactor:1", "prompt");
    let p = p.as_str().unwrap();
    assert!(p.starts_with("Examining Thing:b\nWHY what is n?"), "{p}");
    assert!(p.contains("META") && p.contains("RETURN text") && !p.contains("\nOUT\n"), "{p}");
    ret_slots(&h, "Reactor-1-2", json!({"n": 9}));
    assert_eq!(h.get("Thing:b", "n"), json!(2), "an examination sets nothing");
    assert!(h.get("Reactor:1", "flaw").as_str().unwrap().contains("this frame expects text"), "{}", h.get("Reactor:1", "flaw"));
    ret_text(&h, "Reactor-1-3", "n is one");
    assert_eq!(tops(&h), ["Reactor:1", "Thing:a"], "the examination popped");
    assert_eq!(h.get("Reactor:1", "stack")[1]["m"][1], json!({"role": "tool", "content": "n is one"}), "the finding is the result of the call");
}

#[test]
fn a_frame_that_expects_slots_refuses_a_text_and_a_frame_that_expects_text_refuses_slots() {
    let h = host();
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "mood": "calm", "returns": "text"})), "person");
    h.pump();
    assert!(h.get("Reactor:1", "prompt").as_str().unwrap().contains("RETURN text"));
    ret_slots(&h, "Reactor-1-1", json!({"mood": "x"}));
    assert!(h.get("Reactor:1", "flaw").as_str().unwrap().contains("this frame expects text"), "{}", h.get("Reactor:1", "flaw"));
    let h = host();
    two_frames(&h);
    assert!(h.get("Reactor:1", "prompt").as_str().unwrap().contains("RETURN slots"));
    ret_text(&h, "Reactor-1-1", "hello");
    assert!(h.get("Reactor:1", "flaw").as_str().unwrap().contains("this frame expects slots"), "{}", h.get("Reactor:1", "flaw"));
}

fn answer(h: &Host, rid: &str, calls: J) { feed(h, rid, "done", "tool_calls", "", Some(calls)); }
fn prompt(h: &Host) -> String { h.get("Reactor:1", "prompt").as_str().unwrap().to_string() }
fn flaw(h: &Host) -> String { h.get("Reactor:1", "flaw").as_str().unwrap_or("").to_string() }
fn look(t: &str) -> J { json!({"name": "examine", "arguments": {"targets": [t], "why": "w"}}) }
fn think(t: &str) -> J { json!({"name": "think", "arguments": {"notes": t}}) }

#[test]
fn edit_and_examine_without_a_gate_are_refused_and_nothing_is_run() {
    let h = host();
    h.born("Thing:b", "Thing", props(json!({"n": 2})), "person");
    reactor_at_bottom(&h);
    for (rid, tool) in [("Reactor-1-1", "edit"), ("Reactor-1-2", "examine")] {
        answer(&h, rid, json!([{"name": tool, "arguments": {"targets": ["Thing:b"], "why": "w", "gate": ""}}]));
        assert!(flaw(&h).contains("needs `gate`"), "{tool}: {}", flaw(&h));
        assert_eq!(tops(&h), vec!["Reactor:1"]);
    }
}

#[test]
fn think_keeps_notes_on_the_step_and_a_called_step_has_its_own() {
    let h = host();
    h.born("Thing:b", "Thing", props(json!({"n": 2})), "person");
    reactor_at_bottom(&h);
    answer(&h, "Reactor-1-1", json!([think("plan: read b, then tell"), look("Thing:b")]));
    assert!(!prompt(&h).contains("plan: read b"), "the step gone to does not show the caller's notes: {}", prompt(&h));
    answer(&h, "Reactor-1-2", json!([think("in b"), {"name": "return", "arguments": {"value": "two", "why": "t"}}]));
    assert!(prompt(&h).contains("\nNOTES plan: read b, then tell"), "{}", prompt(&h));
    assert!(!prompt(&h).contains("in b"), "{}", prompt(&h));
}

#[test]
fn a_second_round_without_notes_is_refused() {
    let h = host();
    h.born("Thing:b", "Thing", props(json!({"n": 2})), "person");
    h.born("Thing:c", "Thing", props(json!({"n": 3})), "person");
    reactor_at_bottom(&h);
    answer(&h, "Reactor-1-1", json!([look("Thing:b")]));
    ret_text(&h, "Reactor-1-2", "two");
    answer(&h, "Reactor-1-3", json!([look("Thing:c")]));
    assert!(flaw(&h).contains("think"), "{}", flaw(&h));
    assert_eq!(tops(&h), vec!["Reactor:1"], "nothing was run");
    answer(&h, "Reactor-1-4", json!([think("b is two"), look("Thing:c")]));
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:c"]);
}

#[test]
fn think_alone_is_noted_and_asks_again() {
    let h = host();
    reactor_at_bottom(&h);
    answer(&h, "Reactor-1-1", json!([think("only a thought")]));
    assert!(prompt(&h).contains("\nNOTES only a thought"), "{}", prompt(&h));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"));
}

#[test]
fn a_return_is_refused_while_the_gate_is_not_true_and_is_told_what_it_read() {
    let h = host();
    h.born("Thing:b", "Thing", props(json!({"n": 2})), "person");
    reactor_at_bottom(&h);
    answer(&h, "Reactor-1-1", json!([{"name": "edit", "arguments": {"targets": ["Thing:b"], "why": "raise it", "gate": "this.n > 4"}}]));
    assert!(prompt(&h).contains("\nGATE this.n > 4"), "{}", prompt(&h));
    ret_slots(&h, "Reactor-1-2", json!({}));
    let m = h.get("Reactor:1", "stack").as_array().unwrap().last().unwrap()["m"].clone();
    let m = m.as_array().unwrap();
    assert_eq!(m.len(), 2, "the refused return and its result: {m:?}");
    assert_eq!(m[0]["tool_calls"][0]["function"]["name"], json!("return"));
    let told = m[1]["content"].as_str().unwrap();
    assert!(told.contains("this.n > 4") && told.contains("Thing:b.n = 2"), "{told}");
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:b"]);
    h.write("Thing:b", "n", json!(5), "person");
    h.pump();
    ret_slots(&h, "Reactor-1-3", json!({}));
    assert_eq!(tops(&h), vec!["Reactor:1"], "{}", flaw(&h));
}

#[test]
fn a_failed_return_leaves_whatever_the_gate_says_and_the_caller_is_told() {
    let h = host();
    h.born("Thing:b", "Thing", props(json!({"n": 2})), "person");
    reactor_at_bottom(&h);
    answer(&h, "Reactor-1-1", json!([{"name": "edit", "arguments": {"targets": ["Thing:b"], "why": "raise it", "gate": "this.n > 4"}}]));
    answer(&h, "Reactor-1-2", json!([{"name": "return", "arguments": {"failed": "n cannot be written", "why": "t"}}]));
    assert_eq!(tops(&h), vec!["Reactor:1"], "{}", flaw(&h));
    let top = h.get("Reactor:1", "stack").as_array().unwrap().last().unwrap().clone();
    assert_eq!(top["m"].as_array().unwrap().last().unwrap()["content"], json!("failed: n cannot be written"));
    assert_eq!(h.get("Thing:b", "n"), json!(2));
}

#[test]
fn a_paused_seat_asks_no_model_and_asks_again_when_resumed() {
    let h = host();
    h.born("membrane::Pause:main", "Pause", props(json!({"paused": true})), "person");
    reactor(&h);
    assert_eq!(h.get("Reactor:1", "open"), json!(null), "nothing is asked while paused");
    h.write("membrane::Pause:main", "paused", json!(false), "person");
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-1"), "resuming asks");
    h.write("membrane::Pause:main", "paused", json!(true), "person");
    ret_slots(&h, "Reactor-1-1", json!({}));
    assert_eq!(tops(&h), vec!["Reactor:1"], "the reply already on its way is applied");
    assert_eq!(h.get("Reactor:1", "open"), json!(null), "and nothing more is asked");
}

#[test]
fn the_return_tool_asks_for_running_notes_as_its_why() {
    let h = host();
    two_frames(&h);
    let spec = h.get("membrane::LlmTool:Reactor-1-1:1", "spec");
    let why = spec["function"]["parameters"]["properties"]["why"]["description"].as_str().unwrap().to_string();
    for part in ["running notes", "ids, paths, facts", "only the newest is kept"] { assert!(why.contains(part), "{why}"); }
}

#[test]
fn no_call_tool_asks_the_model_to_be_terse_about_what_it_passes_on() {
    let h = host();
    two_frames(&h);
    for (n, tool) in [(0, "edit"), (3, "examine"), (4, "recall")] {
        let props = h.get(&format!("membrane::LlmTool:Reactor-1-1:{n}"), "spec")["function"]["parameters"]["properties"].clone();
        let (context, why) = (props["context"]["description"].as_str().unwrap().to_string(), props["why"]["description"].as_str().unwrap().to_string());
        assert!(context.contains("ids, paths, facts") && context.contains("sees only this"), "{tool}: {context}");
        assert!(!why.contains("a few words"), "{tool}: {why}");
    }
    assert!(!h.get("Reactor:1", "general").as_str().unwrap().contains("a few words of your reasoning"));
}

#[test]
fn the_why_of_a_return_is_shown_to_the_next_call_as_before() {
    let h = host();
    two_frames(&h);
    call(&h, "Reactor-1-1", "return", json!({"value": {}, "why": "told them it runs"}));
    let p = h.get("Reactor:1", "prompt");
    assert!(p.as_str().unwrap().contains("BEFORE told them it runs"), "{p}");
    call(&h, "Reactor-1-2", "return", json!({"value": {}, "why": "second"}));
    assert!(!h.get("Reactor:1", "prompt").as_str().unwrap().contains("told them it runs"), "the next return replaces it");
}

/// the os peer answers for `os::Process:k`: its names (the peer's answer to a read of them) and then its values
fn peer_answers(h: &Host, values: J) {
    h.feed_val("os::#meta:Process:k", LinkVal::Props(props(json!({"meta": {"class": "Process", "parents": ["Process"], "properties": ["status", "output"], "getters": [], "setters": []}}))), 1.0);
    h.pump();   // the names are known: the values are read, and only now does the peer's answer count
    h.feed_val("os::Process:k", LinkVal::Props(props(values)), 1.0);
    h.pump();
}

#[test]
fn hold_keeps_an_entity_in_front_of_the_model_and_the_frame_stays() {
    let h = host();
    h.set_linked("os", true);   // the peer is up: what it has not answered is pending
    reactor(&h);
    call(&h, "Reactor-1-1", "hold", json!({"targets": ["os::Process:k"], "why": "tell the person the output"}));
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:a"], "a hold pushes and pops nothing");
    assert_eq!(h.get("Reactor:1", "held"), json!([{"t": "os::Process:k", "c": "tell the person the output"}]));
    let top = h.get("Reactor:1", "stack").as_array().unwrap().last().unwrap().clone();
    let m = top["m"].as_array().unwrap();
    assert_eq!(m.len(), 2, "the call and its result are the frame's conversation");
    assert_eq!(m[1], json!({"role": "tool", "content": "holding os::Process:k"}));
    let p = h.get("Reactor:1", "prompt");
    assert!(p.as_str().unwrap().contains("\nHELD\nos::Process:k  # tell the person the output  [pending: "), "the prompt shows the held entity with its why: {p}");
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "the model is asked again in the same frame");
    assert_eq!(h.get("Reactor:1", "pending_n"), json!(1), "what the page says it waits on: the held entity has not answered");
}

#[test]
fn a_program_is_spawned_by_an_edit_and_then_held_from_the_frame_it_returns_to() {
    let h = host();
    h.set_linked("os", true);
    reactor(&h);
    call(&h, "Reactor-1-1", "edit", json!({"targets": ["os::Process:k"], "why": "run it"}));
    h.feed_val("os::#meta:Process:k", LinkVal::Gone, 1.0);
    h.pump();
    ret_slots(&h, "Reactor-1-2", json!({"spawn": {"id": "u1", "argv": ["uname"]}}));
    h.answered("Reactor:1");
    h.pump();
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:a"], "back in the caller: {}", h.get("Reactor:1", "flaw"));
    call(&h, "Reactor-1-3", "hold", json!({"targets": ["os::Process:k"], "why": "tell the person the output"}));
    assert_eq!(h.get("Reactor:1", "held")[0]["t"], json!("os::Process:k"), "{}", h.get("Reactor:1", "flaw"));
}

#[test]
fn the_return_of_a_frame_above_the_bottom_releases_nothing_that_is_held() {
    let h = host();
    h.born("Thing:b", "Thing", props(json!({"n": 2})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "held": [{"t": "Thing:b", "c": "tell the person n"}], "stack": [{"t": "Reactor:1", "c": ""}, {"t": "Thing:b", "c": "look", "k": "examine"}]})), "person");
    h.pump();
    ret_text(&h, "Reactor-1-1", "n is two");
    assert_eq!(tops(&h), vec!["Reactor:1"], "the examination popped");
    assert_eq!(h.get("Reactor:1", "held").as_array().unwrap().len(), 1, "a settled entity stays held while the bottom frame has not returned");
    ret_slots(&h, "Reactor-1-2", json!({}));
    assert_eq!(h.get("Reactor:1", "held"), json!([]), "the bottom frame's return releases it");
}

#[test]
fn a_hold_of_an_entity_with_nothing_pending_is_refused_with_an_explicit_error() {
    let h = host();
    h.born("Thing:b", "Thing", props(json!({"n": 2})), "person");
    reactor(&h);
    call(&h, "Reactor-1-1", "hold", json!({"targets": ["Thing:b"], "why": "tell the person n"}));
    let held = h.get("Reactor:1", "held");
    assert!(held.is_null() || held == json!([]), "nothing is held: {held}");
    let flaw = h.get("Reactor:1", "flaw");
    assert!(flaw.as_str().unwrap().contains("hold(Thing:b) has nothing pending"), "{flaw}");
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:a"], "the frame stays");
}

#[test]
fn a_return_is_refused_while_the_frames_entity_has_not_answered_and_is_not_held() {
    let h = host();
    h.set_linked("os", true);   // the peer is up: what it has not answered is pending
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "stack": [{"t": "Reactor:1", "c": ""}, {"t": "os::Process:k", "c": "run it"}]})), "person");
    h.pump();
    ret_slots(&h, "Reactor-1-1", json!({}));
    assert_eq!(tops(&h), vec!["Reactor:1", "os::Process:k"], "the frame is not popped");
    let flaw = h.get("Reactor:1", "flaw");
    assert!(flaw.as_str().unwrap().contains("os::Process:k is still pending: hold it with the hold tool"), "{flaw}");
    call(&h, "Reactor-1-2", "hold", json!({"targets": ["os::Process:k"], "why": "tell the person the output"}));
    ret_slots(&h, "Reactor-1-3", json!({}));
    assert_eq!(tops(&h), vec!["Reactor:1"], "a held entity may be left");
}

#[test]
fn a_held_entry_stays_while_it_was_pending_and_leaves_at_the_return_after_it_settled() {
    let h = host();
    h.set_linked("os", true);
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "held": [{"t": "os::Process:k", "c": "tell the person the output"}]})), "person");
    h.pump();
    let p = h.get("Reactor:1", "prompt");
    assert!(p.as_str().unwrap().contains("HELD\nos::Process:k  # tell the person the output  [pending: "), "an entity that has not answered shows its reason: {p}");
    ret_slots(&h, "Reactor-1-1", json!({}));
    assert_eq!(h.get("Reactor:1", "held").as_array().unwrap().len(), 1, "it was pending when the model was shown it: it stays");
    peer_answers(&h, json!({"status": "exited", "output": "Darwin"}));
    // the names came first and asked the model again; the values came while that ask was open, so the model answers a screen that still showed them pending
    ret_slots(&h, "Reactor-1-2", json!({}));
    assert_eq!(h.get("Reactor:1", "held").as_array().unwrap().len(), 1, "it was not settled in what the model was shown: it stays");
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-3"), "the settled values ask the model again");
    let p = h.get("Reactor:1", "prompt");
    assert!(p.as_str().unwrap().contains("os::Process:k.output = 'Darwin'"), "{p}");
    ret_slots(&h, "Reactor-1-3", json!({}));
    assert_eq!(h.get("Reactor:1", "held"), json!([]), "it was settled in what the model was shown: it leaves");
}


#[test]
fn an_edit_frame_on_a_file_returns_its_content_and_the_file_is_written() {
    let h = host();
    let d = std::env::temp_dir().join(format!("reactor-text-{}-{}", std::process::id(), common::unique()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("v.txt").to_string_lossy().to_string();
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "returns": "text"})), "person");
    h.pump();
    call(&h, "Reactor-1-1", "edit", json!({"targets": [format!("File:{p}")], "why": "write it", "context": "c"}));
    ret_slots(&h, "Reactor-1-2", json!({"content": "hello\n"}));
    for _ in 0..100 { h.pump(); if std::fs::read_to_string(&p).is_ok() { break; } std::thread::sleep(std::time::Duration::from_millis(10)); }
    assert_eq!(std::fs::read_to_string(&p).unwrap_or_default(), "hello\n", "{}", h.get("Reactor:1", "flaw"));
    assert_eq!(tops(&h), vec!["Reactor:1".to_string()], "the frame was left");
}

#[test]
fn a_frame_on_a_file_shows_what_is_in_it() {
    let h = host();
    let p = std::env::temp_dir().join(format!("reactor-shows-{}-{}.txt", std::process::id(), common::unique()));
    std::fs::write(&p, "the words in the file\n").unwrap();
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "returns": "text"})), "person");
    h.pump();
    call(&h, "Reactor-1-1", "examine", json!({"targets": [format!("File:{}", p.display())], "why": "read it"}));
    for _ in 0..100 { h.pump(); if h.get("Reactor:1", "prompt").as_str().unwrap_or_default().contains("the words in the file") { break; } std::thread::sleep(std::time::Duration::from_millis(10)); }
    let prompt = h.get("Reactor:1", "prompt");
    assert!(prompt.as_str().unwrap().contains("the words in the file"), "{prompt}");
}

#[test]
fn the_model_is_not_asked_before_what_it_is_shown_has_been_read() {
    let h = host();
    h.set_linked("os", true);   // the peer is up: what it has not answered is pending
    h.load_pack("slow", "PACK slow 1\nSlow.text getter: ${'os::Process:k'}['output']\n").unwrap();
    h.born("Slow:1", "Slow", props(json!({})), "person");
    reactor_at_bottom(&h);
    call(&h, "Reactor-1-1", "examine", json!({"targets": ["Slow:1"], "why": "read it"}));
    h.pump();
    assert_eq!(h.get("Reactor:1", "open"), J::Null, "not asked while a value on the screen has not been read: {}", h.get("Reactor:1", "prompt"));
    peer_answers(&h, json!({"output": "the words"}));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"), "{}", h.get("Reactor:1", "prompt"));
    assert!(h.get("membrane::LlmMsg:Reactor-1-2:0", "content").as_str().unwrap().contains("the words"));
}

#[test]
fn several_targets_make_one_step_that_shows_and_sets_them_all() {
    let h = host();
    h.born("Thing:b", "Thing", props(json!({"n": 2})), "person");
    h.born("Thing:c", "Thing", props(json!({"n": 3})), "person");
    reactor_at_bottom(&h);
    call(&h, "Reactor-1-1", "edit", json!({"targets": ["Thing:b", "Thing:c"], "why": "raise both", "gate": "this.n > 4"}));
    assert_eq!(h.get("Reactor:1", "stack").as_array().unwrap().len(), 2, "one step: {}", flaw(&h));
    let p = prompt(&h);
    assert!(p.starts_with("Editing Thing:b, Thing:c\n") && p.contains("Thing:b.n = 2") && p.contains("Thing:c.n = 3"), "{p}");
    ret_slots(&h, "Reactor-1-2", json!({"Thing:b.n": 5, "Thing:c.n": 6}));
    assert_eq!((h.get("Thing:b", "n"), h.get("Thing:c", "n")), (json!(5), json!(6)), "{}", flaw(&h));
}

#[test]
fn a_gate_is_judged_after_the_slots_are_written() {
    let h = host();
    h.born("Thing:b", "Thing", props(json!({"n": 2})), "person");
    reactor_at_bottom(&h);
    call(&h, "Reactor-1-1", "edit", json!({"targets": ["Thing:b"], "why": "raise it", "gate": "this.n > 4"}));
    ret_slots(&h, "Reactor-1-2", json!({"n": 3}));
    assert_eq!(h.get("Thing:b", "n"), json!(3), "what was returned is written");
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:b"], "but the step stays: {}", flaw(&h));
    ret_slots(&h, "Reactor-1-3", json!({"n": 9}));
    assert_eq!(tops(&h), vec!["Reactor:1"], "{}", flaw(&h));
    assert_eq!(h.get("Thing:b", "n"), json!(9));
}

/// the chat forks a job: a new reactor works on it, the chat holds its report
fn forked(h: &Host) {
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    reactor_at_bottom(h);
    call(h, "Reactor-1-1", "fork", json!({"targets": ["Thing:a"], "why": "count the boats", "context": "ctx-9", "gate": "this.n == 2"}));
    h.pump();
}
const FORK: &str = "Reactor:fork-Reactor-1-1";

#[test]
fn a_fork_starts_a_reactor_on_the_job_and_the_caller_holds_its_report_and_may_answer() {
    let h = host();
    forked(&h);
    assert_eq!(h.get("Reactor:1", "held"), json!([{"t": "ForkReport:Reactor-1-1", "c": "count the boats"}]));
    assert_eq!(tops(&h), Vec::<String>::new().into_iter().chain(["Reactor:1".to_string()]).collect::<Vec<_>>(), "the caller stays where it was");
    assert!(h.get("Reactor:1", "prompt").as_str().unwrap().contains("ForkReport:Reactor-1-1  # count the boats"));
    assert_eq!(h.get(FORK, "server"), json!("claude"));
    let p = h.get(FORK, "prompt");
    let p = p.as_str().unwrap();
    assert!(p.starts_with("Working on Thing:a\n") && p.contains("WHY count the boats") && p.contains("CONTEXT ctx-9") && p.contains("GATE this.n == 2") && p.contains("RETURN text"), "{p}");
    assert_eq!(h.get(FORK, "open"), json!("Reactor-fork-Reactor-1-1-1"), "the fork is asked while the caller is");
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-2"));
    ret_text(&h, "Reactor-1-2", "running it");
    assert_eq!(h.get("Reactor:1", "report")["text"], json!("running it"));
    assert_eq!(h.get("Reactor:1", "held"), json!([{"t": "ForkReport:Reactor-1-1", "c": "count the boats"}]), "what is not there yet stays held");
}

#[test]
fn what_a_fork_returns_is_the_report_the_caller_is_asked_about_and_the_fork_is_gone() {
    let h = host();
    forked(&h);
    ret_text(&h, "Reactor-1-2", "running it");
    let fork_ask = "Reactor-fork-Reactor-1-1-1";
    h.write("Thing:a", "n", json!(2), "person");
    h.pump();
    let open = h.get(FORK, "open");
    ret_text(&h, open.as_str().unwrap_or(fork_ask), "two boats");
    h.pump();
    assert_eq!(h.get("ForkReport:Reactor-1-1", "text"), json!("two boats"));
    assert!(!h.exists(FORK), "a fork is asked once for its job and is gone");
    let p = h.get("Reactor:1", "prompt");
    assert!(p.as_str().unwrap().contains("ForkReport:Reactor-1-1.text = 'two boats'"), "{p}");
    assert_ne!(h.get("Reactor:1", "open"), J::Null, "the report asks the caller again");
}

#[test]
fn a_fork_may_give_up_and_its_report_says_why() {
    let h = host();
    forked(&h);
    call(&h, "Reactor-fork-Reactor-1-1-1", "return", json!({"failed": "no boats", "why": "t"}));
    h.pump();
    assert_eq!(h.get("ForkReport:Reactor-1-1", "text"), json!("failed: no boats"));
}

#[test]
fn a_held_entity_that_was_there_and_is_gone_is_shown_once_and_dropped() {
    let h = host();
    reactor_at_bottom(&h);
    call(&h, "Reactor-1-1", "hold", json!({"targets": ["Thing:p"], "why": "a program"}));
    h.born("Thing:p", "Thing", props(json!({"rc": 0})), "person");
    h.pump();
    let stale = h.get("Reactor:1", "open").as_str().unwrap().to_string();
    call(&h, &stale, "think", json!({"notes": "waiting", "why": "t"}));
    let shown = h.get("Reactor:1", "open").as_str().unwrap().to_string();
    again(&h, &shown, "examine", json!({"targets": ["Thing:p"], "why": "look"}));
    h.write("Thing:p", "retire", json!(true), "person");
    h.pump();
    let inner = h.get("Reactor:1", "open").as_str().unwrap().to_string();
    assert!(h.get("Reactor:1", "prompt").as_str().unwrap().contains("Thing:p  # a program  [error: gone"), "shown gone, and that it leaves");
    ret_text(&h, &inner, "it is gone");
    h.pump();
    let after = h.get("Reactor:1", "open").as_str().unwrap().to_string();
    ret_text(&h, &after, "noted");
    assert_eq!(h.get("Reactor:1", "held"), json!([]), "and dropped once an ask has shown it gone");
}

#[test]
fn a_name_is_put_into_the_why_too_and_a_call_waits_for_it() {
    let h = fan_host();
    calls(&h, "Reactor-1-1", json!([{"name": "examine", "arguments": {"targets": ["Thing:a"], "why": "a", "ref": "n"}}, {"name": "examine", "arguments": {"targets": ["Thing:b"], "why": "count is $n"}}]));
    h.pump();
    assert!(!h.exists("Reactor:job-Reactor-1-1-1"), "the second waits");
    let a = job(&h, "Reactor-1-1", 0);
    ret_text(&h, &a, "twelve");
    h.pump();
    let p = h.get("Reactor:job-Reactor-1-1-1", "prompt");
    assert!(p.as_str().unwrap().contains("WHY count is twelve"), "{p}");
}

#[test]
fn an_edit_that_writes_to_a_peer_returns_only_when_the_peer_has_answered_its_writes() {
    let h = host();
    h.set_linked("os", true);
    reactor(&h);
    h.born("Vm:os", "Vm", props(json!({"kind": "peer", "link": "up"})), "person");
    h.pump();
    call(&h, "Reactor-1-1", "edit", json!({"targets": ["os::Process:k"], "why": "run it", "gate": "True"}));
    h.feed_val("os::#meta:Process:k", LinkVal::Gone, 1.0);
    h.pump();
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:a", "os::Process:k"], "the edit opened its frame: {}", h.get("Reactor:1", "flaw"));
    ret_slots(&h, "Reactor-1-2", json!({"spawn": {"id": "u1", "argv": ["uname"]}}));
    assert_eq!(h.get("Reactor:1", "outbox"), json!(1), "one write is on its way");
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:a", "os::Process:k"], "the frame has not returned: the peer has not answered");
    h.answered("Reactor:1");
    h.pump();
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:a"], "answered: back in the caller: {}", h.get("Reactor:1", "flaw"));
}

#[test]
fn an_edit_whose_write_a_peer_refused_has_not_returned_and_the_model_is_told_in_the_result_of_its_return() {
    let h = host();
    h.set_linked("os", true);
    reactor(&h);
    h.born("Vm:os", "Vm", props(json!({"kind": "peer", "link": "up"})), "person");
    h.pump();
    call(&h, "Reactor-1-1", "edit", json!({"targets": ["os::Process:k"], "why": "run it", "gate": "True"}));
    h.feed_val("os::#meta:Process:k", LinkVal::Gone, 1.0);
    h.pump();
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:a", "os::Process:k"], "the edit opened its frame: {}", h.get("Reactor:1", "flaw"));
    ret_slots(&h, "Reactor-1-2", json!({"argv": ["uname"]}));
    h.refuse("Reactor:1", "refused: Process k: .argv is not writable (spawn, stop, signal, stdin, retire)".to_string());
    h.pump();
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:a", "os::Process:k"], "the frame stays: nothing goes back to the caller");
    let top = h.get("Reactor:1", "stack").as_array().unwrap().last().unwrap().clone();
    let told = top["m"].as_array().unwrap().last().unwrap()["content"].to_string();
    assert!(told.contains("a write of your return was refused") && told.contains(".argv is not writable"), "told: {told}");
    assert_eq!(h.get("Reactor:1", "outbox"), json!(0));
    assert_eq!(h.get("Reactor:1", "refused"), J::Null, "told once: it is not shown again as an ERROR");
}

const DIV: &str = "PACK div 1\nIMPORT reactor 1\nThing.n on-setter div:\n  WHEN this.n != None:\n    this.m = 10 / this.n\n";

fn thing_with_a_setter_that_can_fail(h: &Host) {
    h.load_pack("div", DIV).unwrap();
    h.rebuild();
    cliffvm::host::boot_started(h, &serde_json::Map::new(), true);   // the start grants the reactor its reach
    h.pump();
    h.born("Thing:a", "Thing", props(json!({"n": 1})), "person");
    h.born("Reactor:1", "Reactor", props(json!({"server": "claude", "stack": [{"t": "Reactor:1", "c": ""}, {"t": "Thing:a", "c": "a thing", "u": "True"}]})), "person");
    h.pump();
}

#[test]
fn an_edit_whose_write_a_setter_of_the_target_refuses_has_not_returned_and_the_model_is_told_why() {
    let h = host();
    thing_with_a_setter_that_can_fail(&h);
    ret_slots(&h, "Reactor-1-1", json!({"n": 0}));
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:a"], "the frame stays: {}", h.get("Reactor:1", "flaw"));
    let top = h.get("Reactor:1", "stack").as_array().unwrap().last().unwrap().clone();
    let told = top["m"].as_array().unwrap().last().unwrap()["content"].to_string();
    assert!(told.contains("a write of your return was refused") && told.contains("division by zero"), "told: {told}");
    // it writes again, and now it holds
    ret_slots(&h, "Reactor-1-2", json!({"n": 2}));
    assert_eq!(tops(&h), vec!["Reactor:1"], "back in the caller: {}", h.get("Reactor:1", "flaw"));
    assert_eq!(h.get("Thing:a", "m"), json!(5.0));
}

#[test]
fn release_ends_a_hold_and_leaves_the_frame_where_it_is() {
    let h = host();
    h.set_linked("os", true);
    reactor(&h);
    call(&h, "Reactor-1-1", "hold", json!({"targets": ["os::Process:k"], "why": "wait for it"}));
    assert_eq!(h.get("Reactor:1", "held").as_array().unwrap().len(), 1);
    call(&h, "Reactor-1-2", "release", json!({"targets": ["os::Process:k"], "why": "it was never started"}));
    assert_eq!(h.get("Reactor:1", "held"), json!([]), "{}", h.get("Reactor:1", "flaw"));
    assert_eq!(tops(&h), vec!["Reactor:1", "Thing:a"], "release pushes and pops nothing");
    let top = h.get("Reactor:1", "stack").as_array().unwrap().last().unwrap().clone();
    assert_eq!(top["m"].as_array().unwrap().last().unwrap(), &json!({"role": "tool", "content": "released os::Process:k"}));
    assert_eq!(h.get("Reactor:1", "open"), json!("Reactor-1-3"), "the model is asked again in the same frame");
}

#[test]
fn release_of_what_is_not_held_is_an_explicit_error_and_releases_nothing() {
    let h = host();
    h.set_linked("os", true);
    reactor(&h);
    call(&h, "Reactor-1-1", "hold", json!({"targets": ["os::Process:k"], "why": "wait for it"}));
    call(&h, "Reactor-1-2", "release", json!({"targets": ["os::Process:k", "Thing:zz"], "why": "x"}));
    let f = h.get("Reactor:1", "flaw").to_string();
    assert!(f.contains("release(Thing:zz) is not held"), "{f}");
    assert_eq!(h.get("Reactor:1", "held").as_array().unwrap().len(), 1, "nothing was released");
}

#[test]
fn the_model_is_offered_eight_tools_and_release_is_one() {
    let h = host();
    reactor(&h);
    let names: Vec<String> = (0..8).map(|i| h.get(&format!("membrane::LlmTool:Reactor-1-1:{i}"), "spec")["function"]["name"].as_str().unwrap_or("").to_string()).collect();
    assert!(names.contains(&"release".to_string()) && !names.contains(&"".to_string()), "{names:?}");
}

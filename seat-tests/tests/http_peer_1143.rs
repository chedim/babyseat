//! The seat with the REAL graphlink-http peer (docs/graph-link.md, section 18d): `Fetch:<x>.send = {...}` makes the entity `http::Fetch:<x>:<n>` of the peer, the peer makes the request and
//! the receipt `request_result` is written on the handle when it is over. cliffvm has no Fetch effect. The peer is the program of `CLIFFVM_DIST/bin/graphlink-http`.
#![cfg(all(feature = "bin", unix))]
mod common;

use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpListener;

/// a server that answers every request with `body` and 200, its address
fn server(body: &'static str) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || for s in l.incoming().flatten() {
        let mut s = s;
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096]; let _ = s.read(&mut buf);
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
        });
    });
    format!("http://{addr}")
}
/// a read of the peer's entity: the first read of a foreign prop is `pending`, ask again
fn seat_reads(seat: &common::PeerSeat, spec: &str, prop: &str, has: &str) {
    common::wait_for(&format!("{spec}.{prop} to read {has}"), common::WAIT, || { let t = seat.read(spec, prop); if t.contains(has) { Some(()) } else { None } });
}
fn tmp(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("http-peer-{tag}-{}-{}", std::process::id(), common::unique()));
    std::fs::create_dir_all(&d).unwrap();
    d.canonicalize().unwrap()
}

#[test]
fn a_request_written_on_the_handle_is_made_by_the_http_peer_and_its_receipt_lands() {
    let url = server("hello");
    let name = common::peer_name("h");
    let seat = common::start_peer_seat(&tmp("seat"), vec![common::peer_decl("http", &name, "http", &[])], &[]);
    seat.peers_up("http");
    seat.write("Fetch:probe", "send", json!({"id": "f1", "url": format!("{url}/x"), "method": "POST", "body": "ping", "headers": {"X-A": "b"}, "timeout_s": 10}));
    common::wait_for("the receipt", common::WAIT, || { let t = seat.read("Fetch:probe", "request_result"); if t.contains("f1") { Some(t) } else { None } });
    assert_eq!(seat.cliff("${'Fetch:probe'}['request_result']['status']").trim_matches('"'), "ok");
    assert!(seat.cliff("${'Fetch:probe'}['request_result']['body']").contains("hello"));
    assert!(seat.cliff("${'Fetch:probe'}['request_result']['http_status']").contains("200"));
    // the peer's own entity holds the response (a handle's request n is `http::Fetch:<handle>:<n>`)
    seat_reads(&seat, "http::Fetch:probe:1", "status", "ok");
    seat_reads(&seat, "http::Fetch:probe:1", "body", "hello");
    // a second request on the same handle is a new entity of the peer, and its receipt replaces the first
    seat.write("Fetch:probe", "send", json!({"id": "f2", "url": format!("{url}/y")}));
    common::wait_for("the second receipt", common::WAIT, || { let t = seat.cliff("${'Fetch:probe'}['request_result']['id']"); if t.contains("f2") { Some(t) } else { None } });
    seat_reads(&seat, "http::Fetch:probe:2", "http_status", "200");
    // https is spoken (rustls): a closed port is a connection error, not a refusal of the scheme
    seat.write("Fetch:tls", "send", json!({"id": "t1", "url": "https://127.0.0.1:1/"}));
    common::wait_for("the https error", common::WAIT, || { let t = seat.cliff("${'Fetch:tls'}['request_result']['status']"); if t.contains("error") { Some(t) } else { None } });
    assert!(seat.cliff("${'Fetch:tls'}['request_result']['rc']").contains("1"), "a connection error is rc 1");
}

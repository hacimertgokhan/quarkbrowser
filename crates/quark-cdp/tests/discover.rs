//! Tests the `/json/version` discovery parser against a canned HTTP response,
//! so it runs without a real browser.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

#[test]
fn parses_websocket_debugger_url() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let expected = format!("ws://127.0.0.1:{port}/devtools/browser/abc-123");
    let served = expected.clone();

    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        // Read the request (and discard it).
        let mut buf = [0u8; 1024];
        let _ = stream.read(&mut buf);
        let body = format!(r#"{{"Browser":"Chrome/158","webSocketDebuggerUrl":"{served}"}}"#);
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let _ = stream.write_all(resp.as_bytes());
    });

    let url = quark_cdp::browser_ws_url("127.0.0.1", port).expect("discovery");
    assert_eq!(url, expected);
    handle.join().unwrap();
}

#[test]
fn errors_when_field_missing() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 1024];
        let _ = stream.read(&mut buf);
        let body = r#"{"Browser":"Chrome/158"}"#;
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let _ = stream.write_all(resp.as_bytes());
    });
    assert!(quark_cdp::browser_ws_url("127.0.0.1", port).is_err());
    handle.join().unwrap();
}

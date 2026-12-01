//! A minimal, synchronous Chrome DevTools Protocol (CDP) client.
//!
//! Quark deliberately avoids an async runtime here: launching and configuring a
//! browser is a short, sequential conversation, so a blocking client keeps the
//! binary small and the control flow obvious. One command is in flight at a time;
//! responses are matched by id and events are ignored.
//!
//! ```no_run
//! use quark_cdp::CdpClient;
//! let mut cdp = CdpClient::connect_browser("127.0.0.1", 9222)?;
//! let session = cdp.attach_first_page()?;
//! cdp.send("Page.enable", serde_json::json!({}), Some(&session))?;
//! # Ok::<(), quark_cdp::CdpError>(())
//! ```

#![forbid(unsafe_code)]
// CdpError embeds tungstenite::Error, which is large; boxing it would hurt the
// common hot path for a cold error path, so we accept the size.
#![allow(clippy::result_large_err)]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use serde_json::{json, Value};
use thiserror::Error;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

#[derive(Debug, Error)]
pub enum CdpError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("websocket error: {0}")]
    Ws(#[from] tungstenite::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("CDP error {code}: {message}")]
    Protocol { code: i64, message: String },
    #[error("could not discover the DevTools endpoint: {0}")]
    Discovery(String),
    #[error("connection closed before a reply")]
    Closed,
}

pub type Result<T> = std::result::Result<T, CdpError>;

/// A connected CDP client (browser-level websocket).
pub struct CdpClient {
    socket: WebSocket<MaybeTlsStream<TcpStream>>,
    next_id: u64,
}

impl CdpClient {
    /// Discover `webSocketDebuggerUrl` from `http://host:port/json/version` and
    /// connect to it.
    pub fn connect_browser(host: &str, port: u16) -> Result<Self> {
        let ws_url = discover_ws_url(host, port)?;
        Self::connect_url(&ws_url)
    }

    /// Connect to an explicit `ws://` DevTools URL.
    pub fn connect_url(ws_url: &str) -> Result<Self> {
        let (socket, _resp) = tungstenite::connect(ws_url)?;
        Ok(Self { socket, next_id: 0 })
    }

    /// Send a CDP method and wait for its reply. `session` targets a page/target
    /// when attached in flattened mode.
    pub fn send(&mut self, method: &str, params: Value, session: Option<&str>) -> Result<Value> {
        self.next_id += 1;
        let id = self.next_id;
        let mut msg = json!({ "id": id, "method": method, "params": params });
        if let Some(s) = session {
            msg["sessionId"] = Value::String(s.to_string());
        }
        self.socket.send(Message::Text(msg.to_string()))?;
        self.read_reply(id)
    }

    /// Attach to the first page target (creating one if needed) and return the
    /// flattened session id.
    pub fn attach_first_page(&mut self) -> Result<String> {
        let targets = self.send("Target.getTargets", json!({}), None)?;
        let page = targets
            .get("targetInfos")
            .and_then(Value::as_array)
            .and_then(|arr| {
                arr.iter()
                    .find(|t| t.get("type").and_then(Value::as_str) == Some("page"))
            })
            .and_then(|t| t.get("targetId").and_then(Value::as_str))
            .map(str::to_string);

        let target_id = match page {
            Some(id) => id,
            None => self
                .send("Target.createTarget", json!({ "url": "about:blank" }), None)?
                .get("targetId")
                .and_then(Value::as_str)
                .ok_or_else(|| CdpError::Discovery("no targetId from createTarget".into()))?
                .to_string(),
        };

        let attached = self.send(
            "Target.attachToTarget",
            json!({ "targetId": target_id, "flatten": true }),
            None,
        )?;
        attached
            .get("sessionId")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| CdpError::Discovery("no sessionId from attachToTarget".into()))
    }

    fn read_reply(&mut self, id: u64) -> Result<Value> {
        loop {
            let msg = self.socket.read()?;
            let text = match msg {
                Message::Text(t) => t.to_string(),
                Message::Close(_) => return Err(CdpError::Closed),
                // Control frames (Ping/Pong) and binary are not protocol replies.
                _ => continue,
            };
            let v: Value = serde_json::from_str(&text)?;
            if v.get("id").and_then(Value::as_u64) != Some(id) {
                continue; // an event or another command's reply
            }
            if let Some(err) = v.get("error") {
                return Err(CdpError::Protocol {
                    code: err.get("code").and_then(Value::as_i64).unwrap_or(0),
                    message: err
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown")
                        .to_string(),
                });
            }
            return Ok(v.get("result").cloned().unwrap_or(Value::Null));
        }
    }
}

/// Discover the browser-level `webSocketDebuggerUrl` without connecting. Used by
/// the Meridian bridge to report an endpoint another tool can drive.
pub fn browser_ws_url(host: &str, port: u16) -> Result<String> {
    discover_ws_url(host, port)
}

/// Fetch `webSocketDebuggerUrl` via a tiny blocking HTTP GET (localhost only).
///
/// Chrome's DevTools HTTP server keeps the connection alive, so we must not read
/// until EOF — we parse `Content-Length` and read exactly the body.
fn discover_ws_url(host: &str, port: u16) -> Result<String> {
    let mut stream = TcpStream::connect((host, port))?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let req = format!(
        "GET /json/version HTTP/1.1\r\nHost: {host}:{port}\r\nAccept: application/json\r\n\r\n"
    );
    stream.write_all(req.as_bytes())?;

    let mut buf: Vec<u8> = Vec::with_capacity(1024);
    let mut tmp = [0u8; 2048];
    let mut header_end: Option<usize> = None;
    let mut content_len: Option<usize> = None;

    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break, // connection closed
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if header_end.is_none() {
                    if let Some(pos) = find_subslice(&buf, b"\r\n\r\n") {
                        header_end = Some(pos + 4);
                        let headers = String::from_utf8_lossy(&buf[..pos]);
                        content_len = headers
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|v| v.trim().to_string())
                            })
                            .and_then(|v| v.parse::<usize>().ok());
                    }
                }
                if let (Some(he), Some(cl)) = (header_end, content_len) {
                    if buf.len() >= he + cl {
                        break;
                    }
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
            Err(ref e) if e.kind() == std::io::ErrorKind::TimedOut => break,
            Err(e) => return Err(e.into()),
        }
    }

    let he = header_end.ok_or_else(|| CdpError::Discovery("no HTTP header terminator".into()))?;
    let body = &buf[he..];
    let v: Value = serde_json::from_slice(body)
        .map_err(|e| CdpError::Discovery(format!("invalid /json/version body: {e}")))?;
    v.get("webSocketDebuggerUrl")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| CdpError::Discovery("no webSocketDebuggerUrl field".into()))
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

//! A scripted HTTP server on 127.0.0.1 for tests of how the client reads
//! a status a real studio only gives in a state that is hard to stage: a
//! cursor minted before the studio was upgraded (`api/cursor_restart_tests.rs`,
//! `sync/cursor_restart_tests.rs`). Each request's target (path and query)
//! is recorded (with its body) and answered by the test's own function;
//! every answer closes its connection. Also an OAuth token endpoint in a
//! state no studio can be put in on demand (`api/oauth_renew_tests.rs`: a
//! grant past the deadline an older studio set). Not a studio model: anything a real studio can
//! be made to do is tested against one (`tests/it/e2e`).

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

/// The server's address (`http://127.0.0.1:<port>`) and the targets asked
/// so far, in order.
pub(crate) struct Scripted {
    pub url: String,
    asked: Arc<Mutex<Vec<String>>>,
    bodies: Arc<Mutex<Vec<String>>>,
}

impl Scripted {
    /// Serve `answer(target) -> (status, JSON body)` until the test ends.
    pub fn start(answer: impl Fn(&str) -> (u16, String) + Send + 'static) -> Scripted {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = asked.clone();
        let bodies = Arc::new(Mutex::new(Vec::new()));
        let sent = bodies.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { continue };
                let mut buf = [0u8; 4096];
                let mut got = Vec::new();
                while !got.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => got.extend_from_slice(&buf[..n]),
                    }
                }
                let end = got
                    .windows(4)
                    .position(|w| w == b"\r\n\r\n")
                    .map_or(got.len(), |i| i + 4);
                let head = String::from_utf8_lossy(&got[..end]).to_string();
                let length = head
                    .lines()
                    .filter_map(|l| l.split_once(':'))
                    .find(|(k, _)| k.trim().eq_ignore_ascii_case("content-length"))
                    .and_then(|(_, v)| v.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                let mut body = got[end..].to_vec();
                while body.len() < length {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => body.extend_from_slice(&buf[..n]),
                    }
                }
                let target = head.split_whitespace().nth(1).unwrap_or("").to_string();
                log.lock().unwrap().push(target.clone());
                sent.lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&body).to_string());
                let (status, body) = answer(&target);
                let _ = write!(
                    s,
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\n\
                     content-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        Scripted { url, asked, bodies }
    }

    /// The request bodies so far, in order (empty for a GET).
    pub fn bodies(&self) -> Vec<String> {
        self.bodies.lock().unwrap().clone()
    }

    /// The targets asked so far, in order.
    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    /// The targets asked so far whose path is `path`.
    pub fn asked_at(&self, path: &str) -> Vec<String> {
        self.asked()
            .into_iter()
            .filter(|t| t.split('?').next() == Some(path))
            .collect()
    }
}

/// The query parameter `name` of a request target, as sent (still encoded).
pub(crate) fn param<'a>(target: &'a str, name: &str) -> Option<&'a str> {
    let (_, q) = target.split_once('?')?;
    q.split('&')
        .filter_map(|kv| kv.split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
}

/// The body studio 0.75.1+ sends for a cursor it no longer accepts (and for
/// a malformed one, and for a bad `limit`): src/cursor-page.ts `invalid()`
/// (other repo: blygger-studio).
pub(crate) const INVALID_CURSOR: &str =
    r#"{"code":"invalid-input","message":"Invalid cursor for this collection, filters, or order"}"#;

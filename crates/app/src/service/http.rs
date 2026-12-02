//! The local endpoint for integrations (docs/spec/integrations.md#local-endpoint): `POST
//! /v1/has` and `POST /v1/save`, JSON in and out, on the loopback interface while the browser
//! integration is on. Design: Concept 5 in docs/background-service/DESIGN.md (why `tiny_http`, the
//! Host check, no CORS headers).

use super::{Incoming, Reply, Request};
use std::io::{self, Read};
use std::net::TcpListener;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use tiny_http::{Header, Method, Response, Server};

/// Where the endpoint listens.
pub const ADDRESS: &str = "127.0.0.1:47281";
/// Request bodies are a few links and names; anything longer is cut off (and fails to parse).
const MAX_BODY: u64 = 64 * 1024;

/// A listening endpoint; dropping it stops listening.
pub struct Endpoint {
    server: Arc<Server>,
    key: Arc<Mutex<String>>,
    port: u16,
}

impl Endpoint {
    /// Answer requests carrying `key` on `listener` (bound by mdp, or passed by systemd) on
    /// background threads: each goes to `requests` with a reply channel, then `wake` runs.
    pub fn start(
        listener: TcpListener,
        key: &str,
        requests: Sender<Incoming>,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let server = Server::from_listener(listener, None).map_err(io::Error::other)?;
        let port = server
            .server_addr()
            .to_ip()
            .map(|a| a.port())
            .ok_or_else(|| io::Error::other("not a network address"))?;
        let server = Arc::new(server);
        let key = Arc::new(Mutex::new(key.to_owned()));
        let (listening, current) = (server.clone(), key.clone());
        let wake = Arc::new(wake);
        std::thread::spawn(move || {
            for request in listening.incoming_requests() {
                let (requests, key, wake) = (requests.clone(), current.clone(), wake.clone());
                std::thread::spawn(move || {
                    let key = key.lock().unwrap().clone();
                    answer(request, port, &key, &requests, &*wake)
                });
            }
        });
        Ok(Self { server, key, port })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Accept `key` from now on; the old one is refused.
    pub fn set_key(&self, key: &str) {
        key.clone_into(&mut self.key.lock().unwrap());
    }
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        self.server.unblock();
    }
}

fn answer(
    mut request: tiny_http::Request,
    port: u16,
    key: &str,
    requests: &Sender<Incoming>,
    wake: &dyn Fn(),
) -> io::Result<()> {
    let (status, body) = match check(&mut request, port, key) {
        Ok(request) => {
            let (tx, rx) = mpsc::channel();
            let _ = requests.send((request, tx));
            wake();
            let reply = rx.recv().unwrap_or(Reply::Error {
                message: "mdp is exiting".into(),
            });
            (200, serde_json::to_string(&reply)?)
        }
        Err((status, message)) => (
            status,
            serde_json::json!({ "message": message }).to_string(),
        ),
    };
    let json = Header::from_bytes("Content-Type", "application/json").unwrap();
    let response = Response::from_string(body)
        .with_status_code(status)
        .with_header(json);
    request.respond(response)
}

/// The app request in `request`, or the status and message to refuse it with. A page in a
/// browser can make the browser send requests here, but only with its own `Host` (DNS
/// rebinding) and without the key.
fn check(
    request: &mut tiny_http::Request,
    port: u16,
    key: &str,
) -> Result<Request, (u16, &'static str)> {
    let header = |name: &'static str| {
        request
            .headers()
            .iter()
            .find(|h| h.field.equiv(name))
            .map(|h| h.value.as_str().to_owned())
    };
    let host = header("Host").unwrap_or_default();
    if host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}") {
        return Err((403, "wrong Host"));
    }
    let op = match (request.method(), request.url()) {
        (Method::Post, "/v1/has") => "has",
        (Method::Post, "/v1/save") => "save",
        _ => return Err((404, "not found")),
    };
    let sent = header("Authorization").unwrap_or_default();
    if key.is_empty() || !same(sent.strip_prefix("Bearer ").unwrap_or(""), key) {
        return Err((401, "wrong key"));
    }
    let mut body = String::new();
    let read = request.as_reader().take(MAX_BODY).read_to_string(&mut body);
    let bad = (400, "bad request");
    read.map_err(|_| bad)?;
    let mut json: serde_json::Value = serde_json::from_str(&body).map_err(|_| bad)?;
    // The path says what to do; an `op` in the body can't turn it into a launch or a quit.
    json.as_object_mut()
        .ok_or(bad)?
        .insert("op".into(), op.into());
    serde_json::from_value(json).map_err(|_| bad)
}

/// `a == b` in a time that doesn't depend on where they differ, so the key can't be guessed
/// byte by byte.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

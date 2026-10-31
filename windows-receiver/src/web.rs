//! The local web server behind the window. It only listens on this PC, needs a secret token,
//! and refuses requests whose Host header is not the local address (against DNS rebinding).

use crate::app::App;
use serde_json::Value;
use std::io::Read;
use std::sync::Arc;
use tiny_http::{Header, Method, Request, Response, Server as Http};

pub const PREFERRED_PORT: u16 = 47615;
const INDEX: &str = include_str!("index.html");
const MAX_BODY: u64 = 64 * 1024;

pub fn random_token() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    crate::util::hex(&bytes)
}

pub fn url(port: u16, token: &str) -> String {
    format!("http://127.0.0.1:{port}/?t={token}")
}

/// Binds the preferred port, or `None` if something already uses it.
pub fn bind_preferred() -> Option<(Http, u16)> {
    Http::http(("127.0.0.1", PREFERRED_PORT)).ok().map(|s| (s, PREFERRED_PORT))
}

/// Binds any free port on this PC.
pub fn bind_any() -> anyhow::Result<(Http, u16)> {
    let server = Http::http(("127.0.0.1", 0)).map_err(|e| anyhow::anyhow!("{e}"))?;
    let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(0);
    Ok((server, port))
}

/// Serves requests until the process ends.
pub fn serve(server: Http, port: u16, app: Arc<App>) {
    for request in server.incoming_requests() {
        respond(request, port, &app);
    }
}

fn header(request: &Request, name: &str) -> Option<String> {
    request
        .headers()
        .iter()
        .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
        .map(|h| h.value.as_str().to_string())
}

fn json_response(status: u16, value: &Value) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(value.to_string())
        .with_status_code(status)
        .with_header(Header::from_bytes("Content-Type", "application/json").unwrap())
        .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap())
}

fn respond(mut request: Request, port: u16, app: &App) {
    let host = header(&request, "Host").unwrap_or_default().to_lowercase();
    if host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}") {
        let _ = request.respond(Response::from_string("forbidden").with_status_code(403));
        return;
    }
    let path = request.url().split('?').next().unwrap_or("/").to_string();
    let method = match request.method() {
        Method::Get => "GET",
        Method::Post => "POST",
        _ => "OTHER",
    };

    if method == "GET" && (path == "/" || path == "/index.html") {
        let page = Response::from_string(INDEX)
            .with_header(Header::from_bytes("Content-Type", "text/html; charset=utf-8").unwrap())
            .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap());
        let _ = request.respond(page);
        return;
    }
    if !path.starts_with("/api/") {
        let _ = request.respond(Response::from_string("not found").with_status_code(404));
        return;
    }
    if header(&request, "X-Token").as_deref() != Some(app.token.as_str()) {
        let _ = request.respond(json_response(401, &serde_json::json!({"ok": false, "error": "token"})));
        return;
    }
    let mut text = String::new();
    let _ = request.as_reader().take(MAX_BODY).read_to_string(&mut text);
    let body: Value = if text.trim().is_empty() {
        Value::Null
    } else {
        match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(_) => {
                let _ = request.respond(json_response(400, &serde_json::json!({"ok": false, "error": "json"})));
                return;
            }
        }
    };
    let (status, answer) = app.handle(method, &path, &body);
    let _ = request.respond(json_response(status, &answer));
}

//! The window's server: who may talk to it, and what its buttons do.

use materialmic::app::{App, Demo, WebUi};
use materialmic::output::AudioOut;
use materialmic::playback::Playback;
use materialmic::server::{Controller, Server, Stats};
use materialmic::store::Store;
use materialmic::web;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

struct Rig {
    port: u16,
    app: Arc<App>,
}

fn start(demo: Option<Demo>) -> Rig {
    let ui = WebUi::new(false);
    let playback = Arc::new(Playback::default());
    let monitor = Arc::new(Playback::default());
    let server = Arc::new(Server {
        store: Arc::new(Store::open(None).unwrap()),
        ui: ui.clone(),
        playback: playback.clone(),
        monitor: monitor.clone(),
        noise_on: Arc::new(AtomicBool::new(false)),
        controller: Arc::new(Controller::default()),
        stats: Arc::new(Stats::default()),
        name: "TEST-PC".into(),
    });
    let audio = AudioOut::spawn(playback, monitor);
    let app = Arc::new(App::new(server, audio, ui, "secret-token".into(), demo));
    let (http, port) = web::bind_any().unwrap();
    let served = app.clone();
    std::thread::spawn(move || web::serve(http, port, served));
    Rig { port, app }
}

/// A bare-bones HTTP call. Returns (status, body).
fn call(port: u16, method: &str, path: &str, host: &str, token: Option<&str>, body: &str) -> (u16, String) {
    let mut conn = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut request = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n");
    if let Some(t) = token {
        request += &format!("X-Token: {t}\r\n");
    }
    request += &format!("Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len());
    conn.write_all(request.as_bytes()).unwrap();
    let mut raw = String::new();
    conn.read_to_string(&mut raw).unwrap();
    let status = raw.split_whitespace().nth(1).unwrap().parse().unwrap();
    let body = raw.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
    (status, body)
}

fn api(rig: &Rig, method: &str, path: &str, body: Value) -> (u16, Value) {
    let host = format!("127.0.0.1:{}", rig.port);
    let (status, text) = call(rig.port, method, path, &host, Some("secret-token"), &body.to_string());
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

#[test]
fn page_is_open_but_the_api_needs_the_token_and_the_right_host() {
    let rig = start(None);
    let host = format!("127.0.0.1:{}", rig.port);
    let (status, page) = call(rig.port, "GET", "/?t=anything", &host, None, "");
    assert_eq!(status, 200);
    assert!(page.contains("Material Mic"));

    assert_eq!(call(rig.port, "GET", "/api/state", &host, None, "").0, 401);
    assert_eq!(call(rig.port, "GET", "/api/state", &host, Some("wrong"), "").0, 401);
    assert_eq!(call(rig.port, "GET", "/api/state", &host, Some("secret-token"), "").0, 200);
    // A web page on another site reaching this PC through a made-up name is refused.
    assert_eq!(call(rig.port, "GET", "/api/state", "evil.example:80", Some("secret-token"), "").0, 403);
    assert_eq!(call(rig.port, "GET", "/", "evil.example", None, "").0, 403);
    assert_eq!(call(rig.port, "GET", "/nope", &host, None, "").0, 404);
}

#[test]
fn state_describes_a_waiting_receiver() {
    let rig = start(None);
    let (status, state) = api(&rig, "GET", "/api/state", Value::Null);
    assert_eq!(status, 200);
    assert_eq!(state["connected"], false);
    assert!(state["phone"].is_null());
    assert_eq!(state["pc_name"], "TEST-PC");
    assert_eq!(state["monitor"]["enabled"], false);
    assert!(state["stats"]["delay_ms"].as_u64().unwrap() >= 20);
}

#[test]
fn set_needs_a_connected_phone_and_only_known_fields_get_through() {
    let rig = start(None);
    assert_eq!(api(&rig, "POST", "/api/set", json!({"muted": true})).0, 409);
    assert_eq!(api(&rig, "POST", "/api/set", json!({"format_disk": true})).0, 400);

    let demo = start(Some(Demo::new(true)));
    let (status, _) = api(&demo, "POST", "/api/set", json!({"muted": true, "volume": 9.0, "evil": 1, "mic": 2}));
    assert_eq!(status, 200);
    let (_, state) = api(&demo, "GET", "/api/state", Value::Null);
    assert_eq!(state["phone"]["muted"], true);
    assert_eq!(state["phone"]["volume"], 2.0, "volume is limited to 200%");
    assert_eq!(state["phone"]["mic"], 2);
    assert!(state["phone"].get("evil").is_none());
    assert_eq!(state["connected"], true);
}

#[test]
fn pairing_answer_reaches_the_server() {
    let rig = start(None);
    assert_eq!(api(&rig, "POST", "/api/pair", json!({"ok": true})).1["ok"], false, "nothing to answer");
    rig.app.ui.show_fake("Fake phone", "123456");
    let (_, state) = api(&rig, "GET", "/api/state", Value::Null);
    assert_eq!(state["pairing"]["code"], "123456");
    assert_eq!(state["pairing"]["name"], "Fake phone");
    assert_eq!(api(&rig, "POST", "/api/pair", json!({"ok": true})).1["ok"], true);
    let (_, state) = api(&rig, "GET", "/api/state", Value::Null);
    assert!(state["pairing"].is_null());
}

#[test]
fn output_and_monitor_choices_are_saved() {
    let rig = start(None);
    api(&rig, "POST", "/api/output", json!({"name": "Speakers"}));
    api(&rig, "POST", "/api/monitor", json!({"enabled": true, "device": "Headphones", "volume": 0.5}));
    let settings = rig.app.server.store.settings();
    assert_eq!(settings.output, "Speakers");
    assert!(settings.monitor_enabled);
    assert_eq!(settings.monitor_device, "Headphones");
    assert_eq!(settings.monitor_volume, 0.5);
    assert_eq!(rig.app.server.monitor.gain(), 0.5);
    let (_, state) = api(&rig, "GET", "/api/state", Value::Null);
    assert_eq!(state["monitor"]["enabled"], true);
    assert_eq!(state["output"]["wanted"], "Speakers");
}

#[test]
fn forgetting_a_phone_removes_it() {
    let rig = start(None);
    rig.app.server.store.add_phone("abc", "Old phone", &[7u8; 32]).unwrap();
    let (_, state) = api(&rig, "GET", "/api/state", Value::Null);
    assert_eq!(state["phones"][0]["name"], "Old phone");
    api(&rig, "POST", "/api/forget", json!({"id": "abc"}));
    assert!(rig.app.server.store.key_for("abc").is_none());
}

#[test]
fn show_asks_the_window_to_open() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let rig = start(None);
    assert_eq!(api(&rig, "POST", "/api/show", json!({})).1["ok"], false, "no window handler yet");
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    rig.app.set_show_handler(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    });
    assert_eq!(api(&rig, "POST", "/api/show", json!({})).1["ok"], true);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn only_known_links_can_be_opened() {
    let rig = start(None);
    assert_eq!(api(&rig, "POST", "/api/link", json!({"which": "https://evil.example"})).0, 400);
    assert_eq!(api(&rig, "POST", "/api/link", json!({})).0, 400);
}

#[test]
fn state_carries_the_accent_color_when_there_is_one() {
    std::env::set_var("MATERIALMIC_ACCENT", "#0078d4");
    let rig = start(None);
    let (_, state) = api(&rig, "GET", "/api/state", Value::Null);
    assert_eq!(state["accent"], "#0078d4");
    std::env::remove_var("MATERIALMIC_ACCENT");
}

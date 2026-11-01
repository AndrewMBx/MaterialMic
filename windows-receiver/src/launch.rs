//! Finding a receiver that is already running, and the browser fallback.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

fn instance_file() -> Option<PathBuf> {
    crate::store::default_path().map(|p| p.with_file_name("ui.json"))
}

/// Remembers where this receiver's window server is, so a second launch can find it.
pub fn write_instance(port: u16, token: &str) {
    if let Some(path) = instance_file() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, serde_json::json!({"port": port, "token": token}).to_string());
    }
}

/// The URL of a receiver that is already running, if there is one.
pub fn running_instance_url() -> Option<String> {
    let (port, token) = running_instance()?;
    Some(crate::web::url(port, &token))
}

fn running_instance() -> Option<(u16, String)> {
    let text = std::fs::read_to_string(instance_file()?).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let port = v["port"].as_u64()? as u16;
    let token = v["token"].as_str()?.to_string();
    // Nobody listening there means the file is left over from an old run.
    TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_millis(500)).ok()?;
    Some((port, token))
}

/// Asks the receiver that is already running to bring its window up. False if there is none.
pub fn show_running_instance() -> bool {
    let Some((port, token)) = running_instance() else { return false };
    let Ok(mut conn) = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_millis(500))
    else {
        return false;
    };
    let _ = conn.set_read_timeout(Some(Duration::from_secs(2)));
    let request = format!(
        "POST /api/show HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Token: {token}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    if conn.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut answer = String::new();
    let _ = conn.read_to_string(&mut answer);
    answer.contains("200")
}

/// Opens a page in the default browser. Used when the window itself can't be shown.
#[cfg(windows)]
pub fn open_in_browser(url: &str) {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).creation_flags(NO_WINDOW).spawn();
}

#[cfg(not(windows))]
pub fn open_in_browser(url: &str) {
    println!("Open: {url}");
}

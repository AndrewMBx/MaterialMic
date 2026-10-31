//! Opening the window, and finding a receiver that is already running.

use std::path::PathBuf;

fn instance_file() -> Option<PathBuf> {
    crate::store::default_path().map(|p| p.with_file_name("ui.json"))
}

/// Remembers where this receiver's window is, so a second launch can open it instead.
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
    let text = std::fs::read_to_string(instance_file()?).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let port = v["port"].as_u64()? as u16;
    let token = v["token"].as_str()?;
    // Nobody listening there means the file is left over from an old run.
    std::net::TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
        std::time::Duration::from_millis(500),
    )
    .ok()?;
    Some(crate::web::url(port, token))
}

/// Opens the window: as an app window in Edge when it is installed, else in the default browser.
#[cfg(windows)]
pub fn open_ui(url: &str) {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const NO_WINDOW: u32 = 0x0800_0000;

    let edge = ["ProgramFiles(x86)", "ProgramFiles"].iter().find_map(|var| {
        let path = PathBuf::from(std::env::var_os(var)?).join(r"Microsoft\Edge\Application\msedge.exe");
        path.exists().then_some(path)
    });
    if let Some(edge) = edge {
        if Command::new(edge)
            .arg(format!("--app={url}"))
            .arg("--window-size=520,900")
            .creation_flags(NO_WINDOW)
            .spawn()
            .is_ok()
        {
            return;
        }
    }
    let _ = Command::new("cmd").args(["/C", "start", "", url]).creation_flags(NO_WINDOW).spawn();
}

#[cfg(not(windows))]
pub fn open_ui(url: &str) {
    println!("Window: {url}");
}

// A Windows release build is a tray app: no console window. Use `--console` to see messages.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

//! Material Mic receiver. Run it, pair the phone once (the window shows a code to compare),
//! then it reconnects by itself. The window controls the phone's settings in sync.

use anyhow::Result;
use materialmic::app::{App, Demo, WebUi};
use materialmic::output::AudioOut;
use materialmic::playback::Playback;
use materialmic::server::{Controller, Server, Stats};
use materialmic::store::{default_path, Store};
use materialmic::{launch, web};
use serde_json::json;
use std::io::BufRead;
use std::net::TcpListener;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

#[derive(Default)]
struct Args {
    console: bool,
    demo: bool,
    demo_disconnected: bool,
    demo_pairing: bool,
    minimized: bool,
    output: Option<String>,
}

fn parse_args() -> Args {
    let mut args = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--console" => args.console = true,
            "--demo" => args.demo = true,
            "--demo-disconnected" => {
                args.demo = true;
                args.demo_disconnected = true;
            }
            "--demo-pairing" => {
                args.demo = true;
                args.demo_pairing = true;
            }
            "--minimized" => args.minimized = true,
            "--output" => args.output = it.next(),
            _ => {}
        }
    }
    args
}

fn main() -> Result<()> {
    let args = parse_args();
    #[cfg(windows)]
    if args.console {
        // A windowed program has no console of its own; borrow the one it was started from.
        use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }

    // One receiver at a time: if another is running, just show its window.
    let (http, port) = match web::bind_preferred() {
        Some(bound) => bound,
        None => {
            if !args.demo {
                if let Some(url) = launch::running_instance_url() {
                    launch::open_ui(&url);
                    return Ok(());
                }
            }
            web::bind_any()?
        }
    };
    let token = web::random_token();

    let name = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "PC".into());
    let store = Arc::new(Store::open(if args.demo { None } else { default_path() })?);
    if let Some(output) = &args.output {
        store.update_settings(|s| s.output = output.clone())?;
    }
    let playback = Arc::new(Playback::default());
    let monitor = Arc::new(Playback::default());
    let ui = WebUi::new(args.console);
    let server = Arc::new(Server {
        store: store.clone(),
        ui: ui.clone(),
        playback: playback.clone(),
        monitor: monitor.clone(),
        noise_on: Arc::new(AtomicBool::new(false)),
        controller: Arc::new(Controller::default()),
        stats: Arc::new(Stats::default()),
        name: name.clone(),
    });
    let audio = AudioOut::spawn(playback, monitor);
    let demo = args.demo.then(|| Demo::new(!args.demo_disconnected));
    let app = Arc::new(App::new(server.clone(), audio, ui.clone(), token.clone(), demo));
    app.apply_saved_settings();

    if args.demo {
        if args.demo_pairing {
            ui.show_fake("Galaxy S20 FE", "482913");
        }
    } else {
        let listener = TcpListener::bind("0.0.0.0:0")?;
        let tcp_port = listener.local_addr()?.port();
        // Keep the announcement alive for as long as the program runs.
        std::mem::forget(advertise(&name, &store.pc_id(), tcp_port)?);
        let server = server.clone();
        std::thread::spawn(move || {
            let _ = server.serve(listener);
        });
        launch::write_instance(port, &token);
    }
    {
        let app = app.clone();
        std::thread::spawn(move || web::serve(http, port, app));
    }

    let url = web::url(port, &token);
    if args.console || cfg!(not(windows)) {
        println!("Material Mic receiver \"{name}\". Window: {url}");
    }
    if !args.minimized && !args.demo && cfg!(windows) {
        launch::open_ui(&url);
    }

    if args.console {
        println!("Commands: mute, unmute, vol <0-2>, echo|noise|gain on|off, state, stats, quit");
        console_loop(&app)?;
        return Ok(());
    }
    #[cfg(windows)]
    {
        materialmic::tray::run(app, url)?;
    }
    #[cfg(not(windows))]
    loop {
        std::thread::park();
    }
    #[allow(unreachable_code)]
    Ok(())
}

fn console_loop(app: &Arc<App>) -> Result<()> {
    let controller = &app.server.controller;
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let words: Vec<&str> = line.split_whitespace().collect();
        if app.ui.current().is_some() {
            app.ui.answer(matches!(words.first(), Some(&"y") | Some(&"s")));
            continue;
        }
        let ok = match words.as_slice() {
            ["mute"] => controller.set(json!({"muted": true})),
            ["unmute"] => controller.set(json!({"muted": false})),
            ["vol", v] => v.parse::<f64>().is_ok_and(|v| controller.set(json!({"volume": v.clamp(0.0, 2.0)}))),
            [fx @ ("echo" | "noise" | "gain"), onoff @ ("on" | "off")] => {
                controller.set(json!({ *fx: *onoff == "on" }))
            }
            ["state"] => {
                println!("{}", serde_json::to_string_pretty(&controller.state())?);
                true
            }
            ["stats"] => {
                println!("{}", serde_json::to_string_pretty(&app.state()["stats"])?);
                true
            }
            ["quit"] => break,
            [] => true,
            _ => false,
        };
        if !ok {
            println!("Not done (is the phone connected? is the command right?).");
        }
    }
    Ok(())
}

fn advertise(name: &str, id: &str, port: u16) -> Result<mdns_sd::ServiceDaemon> {
    use mdns_sd::{ServiceDaemon, ServiceInfo};
    let daemon = ServiceDaemon::new()?;
    let host = format!("{}.local.", name.to_lowercase().replace(' ', "-"));
    let props = [("v", "1"), ("id", id), ("name", name)];
    let info = ServiceInfo::new("_materialmic._tcp.local.", id, &host, "", port, &props[..])?
        .enable_addr_auto();
    daemon.register(info)?;
    Ok(daemon)
}

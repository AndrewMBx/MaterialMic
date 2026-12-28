// A Windows release build is a tray app: no console window. Use `--console` to see messages.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

//! Material Mic receiver. Run it, pair the phone once (the window shows a code to compare),
//! then it reconnects by itself. The window controls the phone's settings in sync.

use anyhow::Result;
use materialmic::app::{App, Demo, PairingUi};
use materialmic::output::AudioOut;
use materialmic::playback::Playback;
use materialmic::server::{Controller, Server, Stats};
use materialmic::store::{default_path, Store};
use serde_json::json;
use std::io::BufRead;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

#[derive(Default)]
struct Args {
    console: bool,
    demo: bool,
    demo_disconnected: bool,
    demo_pairing: bool,
    minimized: bool,
    /// The id of the receiver this one replaces: wait for it to end before starting.
    after: Option<u32>,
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
            "--after" => args.after = it.next().and_then(|v| v.parse().ok()),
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

    // Started by the one it replaces (stronger noise removal): let that one finish closing first.
    #[cfg(windows)]
    if let Some(pid) = args.after {
        materialmic::winshell::wait_for_exit(pid, 15_000);
    }

    // One receiver at a time: if another is running (or still starting), show its window and leave.
    #[cfg(windows)]
    if !args.demo && materialmic::single::another_is_running("Local\\MaterialMic.Receiver") {
        if !args.minimized {
            for _ in 0..15 {
                if materialmic::winshell::show_running_instance() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(150));
            }
        }
        return Ok(());
    }

    let name = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "PC".into());
    let store = Arc::new(Store::open(if args.demo { None } else { default_path() })?);
    if let Some(output) = &args.output {
        store.update_settings(|s| s.output = output.clone())?;
    }
    let playback = Arc::new(Playback::default());
    let monitor = Arc::new(Playback::default());
    let ui = PairingUi::new(args.console);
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
    let app = Arc::new(App::new(server.clone(), audio, ui.clone(), demo));
    app.apply_saved_settings();
    if !args.demo && !args.console {
        materialmic::update::clean_swap_leftovers();
        app.start_updates();
    }

    if args.demo {
        if args.demo_pairing {
            ui.show_fake("Phone", "482913");
        }
    } else {
        let listener = store.listen()?;
        let tcp_port = listener.local_addr()?.port();
        // Keep the announcement alive for as long as the program runs.
        let daemon = advertise(&server.display_name(), &store.pc_id(), tcp_port)?;
        app.wake.set_control_port(tcp_port);
        app.wake.watch(&daemon);
        app.set_advertiser(materialmic::app::Advertiser { daemon, id: store.pc_id(), port: tcp_port });
        let server = server.clone();
        #[cfg(windows)]
        materialmic::bluetooth::serve(server.clone());
        materialmic::probe::serve(server.clone(), tcp_port);
        std::thread::spawn(move || {
            let _ = server.serve(listener);
        });
    }
    if args.console {
        println!("Material Mic receiver \"{name}\".");
    }

    if args.console {
        println!("Commands: mute, unmute, vol <0-3>, echo|noise|gain on|off, state, stats, quit");
        console_loop(&app)?;
        return Ok(());
    }
    #[cfg(windows)]
    materialmic::winshell::run(app, !args.minimized);
    #[cfg(not(windows))]
    {
        // The window is Windows-only; elsewhere the receiver is driven from the console.
        println!("No window on this system. Commands: mute, unmute, vol <0-3>, echo|noise|gain on|off, state, stats, quit");
        console_loop(&app)?;
        Ok(())
    }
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
            ["vol", v] => v.parse::<f64>().is_ok_and(|v| controller.set(json!({"volume": v.clamp(0.0, 3.0)}))),
            [fx @ ("echo" | "noise" | "gain"), onoff @ ("on" | "off")] => {
                controller.set(json!({ *fx: *onoff == "on" }))
            }
            ["state"] => {
                println!("{}", serde_json::to_string_pretty(&controller.state())?);
                true
            }
            ["stats"] => {
                println!("{:?}", app.snapshot().stats);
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

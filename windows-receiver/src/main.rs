//! Console receiver. Run it, pair the phone once, then it reconnects by itself.

use anyhow::Result;
use materialmic::output;
use materialmic::playback::Playback;
use materialmic::server::{Controller, Server, Stats, Ui};
use materialmic::store::{default_path, Store};
use serde_json::json;
use std::io::BufRead;
use std::net::TcpListener;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct ConsoleUi {
    pending: Mutex<Option<Sender<bool>>>,
}

impl Ui for ConsoleUi {
    fn confirm_pairing(&self, phone_name: &str, code: &str) -> bool {
        let (tx, rx) = mpsc::channel();
        *self.pending.lock().unwrap() = Some(tx);
        println!("\nPairing with \"{phone_name}\". Code: {code}");
        println!("If the phone shows the same code, type y and press Enter (n to refuse).");
        let answer = rx.recv_timeout(Duration::from_secs(60)).unwrap_or(false);
        *self.pending.lock().unwrap() = None;
        answer
    }

    fn log(&self, message: &str) {
        println!("{message}");
    }
}

fn main() -> Result<()> {
    let mut device = "CABLE Input".to_string();
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--output") {
        if let Some(name) = args.get(i + 1) {
            device = name.clone();
        }
    }

    let name = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "PC".into());
    let store = Arc::new(Store::open(default_path())?);
    let playback = Arc::new(Playback::default());
    let monitor = Arc::new(Playback::default());
    let controller = Arc::new(Controller::default());
    let ui = Arc::new(ConsoleUi { pending: Mutex::new(None) });
    let stats = Arc::new(Stats::default());

    let output = output::start(&device, playback.clone())?;
    println!("Playing on: {}", output.device_name);

    let listener = TcpListener::bind("0.0.0.0:0")?;
    let port = listener.local_addr()?.port();
    let _mdns = advertise(&name, &store.pc_id(), port)?;
    println!("Material Mic receiver \"{name}\" is waiting on port {port}.");
    println!("Commands: mute, unmute, vol <0-2>, echo|noise|gain on|off, state, stats, quit");

    let server = Arc::new(Server {
        store,
        ui: ui.clone(),
        playback: playback.clone(),
        monitor: monitor.clone(),
        noise_on: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        controller: controller.clone(),
        stats: stats.clone(),
        name,
    });
    {
        let server = server.clone();
        std::thread::spawn(move || {
            let _ = server.serve(listener);
        });
    }

    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let words: Vec<&str> = line.split_whitespace().collect();
        if let Some(tx) = ui.pending.lock().unwrap().as_ref() {
            let _ = tx.send(matches!(words.first(), Some(&"y") | Some(&"s")));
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
                use std::sync::atomic::Ordering::Relaxed;
                println!(
                    "packets {} lost {} rejected {} underruns {} dropped samples {} jitter {:.1} ms, delay {} ms",
                    stats.packets.load(Relaxed),
                    stats.lost.load(Relaxed),
                    stats.rejected.load(Relaxed),
                    playback.underruns.load(Relaxed),
                    playback.dropped.load(Relaxed),
                    stats.jitter_ms10.load(Relaxed) as f32 / 10.0,
                    playback.target_ms(),
                );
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

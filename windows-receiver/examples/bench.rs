//! How long a frame takes to draw: `cargo run --release --example bench`.
use materialmic::app::*;
use materialmic::gfx::Canvas;
use materialmic::store::Shortcut;
use materialmic::strings::PT;
use materialmic::theme::palette;
use materialmic::ui::{Input, Ui, DEFAULT_SIZE};
use std::time::Instant;

fn snap(levels: [u8; 3]) -> Snapshot {
    Snapshot {
        qr: None,
        pairable: Vec::new(),
        inviting: None,
        invite_result: None,
        pc_name: "DESKTOP".into(), phone_name: "Galaxy".into(), phone_id: String::new(),
        phone: Some(PhoneState { muted: false, volume: 1.0, echo: true, noise: true, gain: false, stereo: false, low_latency: false, bitrate: 0, can_echo: true, can_gain: true, can_stereo: true, mic: None, mics: (0..9).map(|i| (i, format!("Microfone {i}"))).collect() }),
        levels,
        spectrum: Vec::new(),
        gate_db: -50.0,
        input_peak: 0.0,
        output: Output { devices: vec!["CABLE Input".into()], wanted: "CABLE Input".into(), current: "CABLE Input".into(), error: false },
        monitor: Monitor { enabled: false, device: String::new(), volume: 1.0, error: false },
        phone_stats: Vec::new(),
        phones: vec![("a".into(), "Galaxy".into())], nearby: vec![], trying: None, failed: None,
        stats: StatsView { codec: 1, channels: 1, delay_ms: 40, lost: 0, jitter_ms: 1.2, calib_left_ms: 0, calib_result: 0 },
        prefs: Prefs { shortcuts: vec![Shortcut { action: "toggle_mute".into(), mods: 3, key: 0x4D, enabled: true }], close_to_tray: true, pc_name: String::new(), theme: 0, animations: true, classic_window: false, accent: None, send: Default::default(), plain_surfaces: false, scheme: 0, pc_gain: false, fx: Default::default(), tray_red: false, mute_sound: true, mute_vary: true, classic_sounds: false, link_sound: true, autostart: false , update_mode: materialmic::update::Mode::Notify, update_channel: Default::default() },
        version: "x",
        update: materialmic::update::Status::Idle, strong: Default::default(), pairing: None,
    }
}

fn click(ui: &mut Ui, cv: &mut Canvas, snap: &Snapshot, now: &mut u64, at: (f32, f32)) {
    for (down, pressed, released) in [(false, false, false), (true, true, false), (false, false, true), (false, false, false), (false, false, false)] {
        *now += 120;
        ui.frame(cv, snap, &Input { mouse: at, down, pressed, released, now_ms: *now, dt: 0.12, ..Input::default() });
    }
    for _ in 0..40 {
        *now += 40;
        ui.frame(cv, snap, &Input { mouse: at, now_ms: *now, dt: 0.04, ..Input::default() });
    }
}

fn main() {
    let scale = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(1.0f32);
    let size = DEFAULT_SIZE;
    let mk = || {
        let cv = Canvas::new((size.0 * scale) as u32, (size.1 * scale) as u32, scale).unwrap();
        let ui = Ui::new(palette(Some([0x67, 0x50, 0xa4]), true), &PT);
        (cv, ui)
    };
    // `bench 1.0 picker 30`: only the scenarios with this word, for this many frames (to profile).
    let only = std::env::args().nth(2);
    let frames: usize = std::env::args().nth(3).and_then(|v| v.parse().ok()).unwrap_or(200);
    let run = |name: &str, setup: &dyn Fn(&mut Ui, &mut Canvas, &Snapshot, &mut u64), mouse: &dyn Fn(usize) -> ((f32, f32), bool)| {
        // A name ending in "+color" changes the accent on every second frame, like a drag does.
        let recolor = name.ends_with("+color");
        if only.as_deref().is_some_and(|w| !name.contains(w)) {
            return;
        }
        let (mut cv, mut ui) = mk();
        let sn = snap([10, 20, 10]);
        let mut now = 5000u64;
        setup(&mut ui, &mut cv, &sn, &mut now);
        let n = frames;
        let t = Instant::now();
        for i in 0..n {
            now += 16;
            let (m, down) = mouse(i);
            if recolor && i % 2 == 0 {
                let hue = (i * 7 % 360) as f32;
                ui.set_theme(palette(Some(materialmic::theme::oklch(0.7, 0.12, hue)[..3].try_into().unwrap()), true));
            }
            ui.frame(&mut cv, &sn, &Input { mouse: m, down, pressed: down && i == 0, now_ms: now, dt: 1.0 / 60.0, ..Input::default() });
        }
        println!("scale {scale}: {name}: {:.2} ms per frame", t.elapsed().as_secs_f64() * 1000.0 / n as f64);
    };
    let still: &dyn Fn(usize) -> ((f32, f32), bool) = &|_| ((-10.0, -10.0), false);
    run("main window, still", &|_, _, _, _| {}, still);
    let open_prefs = |ui: &mut Ui, cv: &mut Canvas, sn: &Snapshot, now: &mut u64| click(ui, cv, sn, now, (562.0, 26.0));
    run("prefs open (system page), still", &open_prefs, still);
    // The mouse sweeping over the categories.
    run("prefs, mouse over categories", &open_prefs, &|i| ((96.0, 130.0 + (i % 6) as f32 * 48.0 + 5.0 * ((i / 6) % 4) as f32), false));
    let appearance = |ui: &mut Ui, cv: &mut Canvas, sn: &Snapshot, now: &mut u64| {
        click(ui, cv, sn, now, (562.0, 26.0));
        click(ui, cv, sn, now, (96.0, 182.0));
    };
    run("prefs appearance, still", &appearance, still);
    let picker = |ui: &mut Ui, cv: &mut Canvas, sn: &Snapshot, now: &mut u64| {
        appearance(ui, cv, sn, now);
        click(ui, cv, sn, now, (629.0, 229.0));
    };
    run("picker open, still", &picker, still);
    run("picker open, dragging", &picker, &|i| ((300.0 + (i % 100) as f32 * 3.0, 300.0), true));
    run("picker drag +color", &picker, &|i| ((300.0 + (i % 100) as f32 * 3.0, 300.0), true));
    let popup = |ui: &mut Ui, cv: &mut Canvas, sn: &Snapshot, now: &mut u64| click(ui, cv, sn, now, (150.0, 326.0));
    run("dropdown open, still", &popup, still);
    // The wheel turning over the list: the mouse stays in it and `wheel` is set by the closure below.
}

//! How long a frame takes to draw: `cargo run --release --example bench`.
use materialmic::app::*;
use materialmic::gfx::Canvas;
use materialmic::store::Shortcut;
use materialmic::strings::PT;
use materialmic::theme::palette;
use materialmic::ui::{Input, Ui, DEFAULT_SIZE};
use std::time::Instant;

fn snap(levels: [u8; 2]) -> Snapshot {
    Snapshot {
        pc_name: "DESKTOP".into(), phone_name: "Galaxy".into(),
        phone: Some(PhoneState { muted: false, volume: 1.0, echo: true, noise: true, gain: false, stereo: false, low_latency: false, can_echo: true, can_gain: true, can_stereo: true, mic: None, mics: vec![] }),
        levels,
        output: Output { devices: vec!["CABLE Input".into()], wanted: "CABLE Input".into(), current: "CABLE Input".into(), error: false },
        monitor: Monitor { enabled: false, device: String::new(), volume: 1.0, error: false },
        phones: vec![("a".into(), "Galaxy".into())], nearby: vec![], trying: None, failed: None,
        stats: StatsView { delay_ms: 40, lost: 0, jitter_ms: 1.2 },
        prefs: Prefs { shortcuts: vec![Shortcut { action: "toggle_mute".into(), mods: 3, key: 0x4D, enabled: true }], minimize_to_tray: true, pc_name: String::new(), theme: 0, animations: true, experimental_window: false, accent: None, send: Default::default(), plain_surfaces: false, tray_red: false, mute_sound: true, mute_vary: true, link_sound: true, autostart: false },
        version: "x", pairing: None,
    }
}

fn main() {
    for scale in [1.0f32, 1.5, 2.0] {
        let mut cv = Canvas::new((DEFAULT_SIZE.0 * scale) as u32, (DEFAULT_SIZE.1 * scale) as u32, scale).unwrap();
        let mut ui = Ui::new(palette(Some([0x67, 0x50, 0xa4]), true), &PT);
        let mut input = Input { mouse: (-10.0, -10.0), dt: 1.0 / 60.0, ..Input::default() };
        for i in 0..40 { input.now_ms += 16; ui.frame(&mut cv, &snap([i % 50, 20]), &input); }
        let n = 300;
        let t = Instant::now();
        for i in 0..n { input.now_ms += 16; ui.frame(&mut cv, &snap([(i % 60) as u8, 20]), &input); }
        println!("scale {scale}: {:.2} ms per frame", t.elapsed().as_secs_f64() * 1000.0 / n as f64);
    }
}

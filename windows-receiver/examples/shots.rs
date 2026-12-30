//! Writes PNG pictures of the window (for checking the look without Windows).
//! `cargo run --example shots -- OUT_DIR`

use materialmic::app::*;
use materialmic::gfx::Canvas;
use materialmic::store::Shortcut;
use materialmic::strings::{EN, PT};
use materialmic::theme::palette;
use materialmic::ui::{Input, Ui, DEFAULT_SIZE, MENU_H, MENU_SHADOW, MENU_W};

fn phone(stereo: bool) -> PhoneState {
    PhoneState {
        muted: false,
        volume: 1.0,
        echo: true,
        noise: true,
        gain: false,
        stereo,
        low_latency: false,
        bitrate: 0,
        can_echo: true,
        can_gain: true,
        can_stereo: true,
        mic: None,
        mics: vec![(1, "Microfone embutido (base)".into()), (2, "Microfone embutido (topo)".into())],
    }
}

fn snapshot(connected: bool) -> Snapshot {
    Snapshot {
        qr: None,
        pairable: Vec::new(),
        inviting: None,
        invite_result: None,
        pc_name: "DESKTOP-ANDREW".into(),
        phone_name: "Galaxy S20 FE".into(),
        phone_id: String::new(),
        phone: connected.then(|| phone(false)),
        levels: [34, 20, 30],
        spectrum: Vec::new(),
        gate_db: -50.0,
        input_peak: 0.0,
        output: Output {
            devices: vec!["CABLE Input (VB-Audio Virtual Cable)".into(), "Alto-falantes (Realtek Audio)".into()],
            wanted: "CABLE Input".into(),
            current: "CABLE Input (VB-Audio Virtual Cable)".into(),
            error: false,
        },
        monitor: Monitor { enabled: false, device: String::new(), volume: 1.0, error: false },
        phone_stats: Vec::new(),
        phones: vec![("a".into(), "Galaxy S20 FE".into()), ("b".into(), "Redmi Note 12".into())],
        nearby: vec!["a".into()],
        trying: None,
        failed: None,
        stats: StatsView { codec: 1, channels: 1, delay_ms: 40, lost: 0, jitter_ms: 1.2, calib_left_ms: 0, calib_result: 0 },
        prefs: Prefs { shortcuts: vec![Shortcut { action: "toggle_mute".into(), mods: 3, key: 0x4D, enabled: true }, Shortcut { action: "toggle_noise".into(), mods: 3, key: 0x4E, enabled: true }, Shortcut { action: "disconnect".into(), mods: 0, key: 0, enabled: false }], close_to_tray: true, pc_name: String::new(), theme: 0, animations: true, classic_window: false, accent: None, send: Default::default(), plain_surfaces: false, scheme: 0, pc_gain: false, fx: Default::default(), tray_red: false, mute_sound: true, mute_vary: true, classic_sounds: false, link_sound: true, autostart: false, update_mode: materialmic::update::Mode::Notify, update_channel: Default::default() },
        version: "0.0.10",
        update: materialmic::update::Status::Idle, strong: Default::default(),
        pairing: None,
    }
}

fn shot(dir: &str, name: &str, snap: &Snapshot, accent: [u8; 3], dark: bool, scale: f32, size: (f32, f32), setup: impl Fn(&mut Ui, &mut Canvas, &Snapshot)) {
    let strings = if name.starts_with("en") { &EN } else { &PT };
    let mut cv = Canvas::new((size.0 * scale) as u32, (size.1 * scale) as u32, scale).unwrap();
    cv.set_lcd(!name.contains("gray"));
    let mut ui = Ui::new(materialmic::theme::palette_styled(Some(accent), dark, snap.prefs.plain_surfaces, snap.prefs.scheme), strings);
    setup(&mut ui, &mut cv, snap);
    let t = std::time::Instant::now();
    // Let everything that animates (a dialog opening) come to rest first.
    let mut input = Input { mouse: (-10.0, -10.0), rounded: name.contains("round"), dt: 1.0 / 60.0, ..Input::default() };
    if !name.contains("popup") {
        for k in 0..90 {
            input.now_ms = 20_000 + k * 16;
            ui.frame(&mut cv, snap, &input);
        }
    }
    let one = std::time::Instant::now();
    ui.frame(&mut cv, snap, &input);
    println!("{name}: last frame {:?}", one.elapsed());
    if name.contains("round") {
        let (w, h) = (cv.width() as usize, cv.height() as usize);
        materialmic::gfx::round_corners(cv.pixels_mut(), w, h, (22.0 * scale) as usize);
    }
    println!("{name}: frame {:?}", t.elapsed());
    cv.pixmap().save_png(format!("{dir}/{name}.png")).unwrap();
}

fn click(ui: &mut Ui, cv: &mut Canvas, snap: &Snapshot, at: (f32, f32)) {
    cv.set_dry(true);
    for (pressed, released) in [(true, false), (false, true)] {
        let input = Input { mouse: at, down: pressed, pressed, released, now_ms: 10_000, ..Input::default() };
        ui.frame(cv, snap, &input);
    }
    cv.set_dry(false);
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let blue = [0x00, 0x78, 0xd4];
    let nothing = |_: &mut Ui, _: &mut Canvas, _: &Snapshot| {};
    let size = DEFAULT_SIZE;
    shot(&dir, "round-connected-dark", &snapshot(true), blue, true, 1.0, size, nothing);
    shot(&dir, "round-waiting-light", &snapshot(false), blue, false, 1.0, size, nothing);
    shot(&dir, "connected-light", &snapshot(true), blue, false, 1.0, size, nothing);
    shot(&dir, "connected-dark", &snapshot(true), blue, true, 1.0, size, nothing);
    shot(&dir, "connected-dark-150", &snapshot(true), [0x10, 0x7c, 0x10], true, 1.5, size, nothing);
    shot(&dir, "en-waiting-light", &snapshot(false), [0xe8, 0x11, 0x23], false, 1.0, size, nothing);
    let mut first = snapshot(false);
    first.phones.clear();
    shot(&dir, "waiting-first-dark", &first, [0x87, 0x64, 0xb8], true, 1.0, size, nothing);
    let mut stereo = snapshot(true);
    stereo.phone = Some(phone(true));
    stereo.monitor.enabled = true;
    stereo.output.devices.remove(0);
    shot(&dir, "stereo-listen-nocable-light", &stereo, blue, false, 1.0, (640.0, 548.0), nothing);
    let mut update = snapshot(true);
    update.update = materialmic::update::Status::Available("0.1.1".into());
    shot(&dir, "update-dark", &update, blue, true, 1.0, size, nothing);
    let mut pairing = snapshot(true);
    pairing.pairing = Some(("Galaxy S20 FE".into(), "482913".into()));
    shot(&dir, "pairing-dark", &pairing, blue, true, 1.0, size, nothing);
    shot(&dir, "forget-undo", &snapshot(true), blue, true, 1.0, size, |ui, cv, snap| {
        click(ui, cv, snap, (460.0, 26.0));
        // The cross of the second phone; the notice with "Undo" drops in from the top.
        for step in 0..40u64 {
            let t = 18_000 + step * 33;
            ui.frame(cv, snap, &Input { mouse: (536.0, 346.0), now_ms: t, dt: 0.033, ..Input::default() });
        }
        for (i, (pressed, released)) in [(true, false), (false, true), (false, false)].into_iter().enumerate() {
            ui.frame(cv, snap, &Input { mouse: (536.0, 346.0), down: pressed, pressed, released, now_ms: 19_400 + i as u64 * 60, dt: 0.06, ..Input::default() });
        }
        for step in 0..40u64 {
            let o = ui.frame(cv, snap, &Input { mouse: (536.0, 346.0), now_ms: 19_580 + step * 10, dt: 0.01, ..Input::default() });
            let _ = o;
        }
    });
    shot(&dir, "phones-light", &snapshot(true), blue, false, 1.0, size, |ui, cv, snap| click(ui, cv, snap, (460.0, 26.0)));
    shot(&dir, "prefs-dark", &snapshot(true), blue, true, 1.0, size, |ui, cv, snap| click(ui, cv, snap, (562.0, 26.0)));
    for (i, name) in ["system", "look", "keys", "sounds", "link", "about"].iter().enumerate() {
        let y = 230.0 - 96.0 + i as f32 * 48.0;
        shot(&dir, &format!("prefs-{name}-dark"), &snapshot(true), blue, true, 1.0, size, move |ui, cv, snap| {
            click(ui, cv, snap, (562.0, 26.0));
            click(ui, cv, snap, (96.0, y));
        });
    }
    shot(&dir, "prefs-picker-dark", &snapshot(true), blue, true, 1.0, size, |ui, cv, snap| {
        click(ui, cv, snap, (562.0, 26.0));
        click(ui, cv, snap, (96.0, 134.0 + 48.0));
        click(ui, cv, snap, (629.0, 229.0));
        click(ui, cv, snap, (420.0, 290.0));
    });
    for (name, dark, gray) in [("dark-black", true, [0x10, 0x10, 0x10]), ("dark-white", true, [0xf0, 0xf0, 0xf0]), ("light-black", false, [0x10, 0x10, 0x10]), ("light-white", false, [0xf0, 0xf0, 0xf0])] {
        shot(&dir, &format!("prefs-gray-{name}"), &snapshot(true), gray, dark, 1.0, size, |ui, cv, snap| {
            click(ui, cv, snap, (562.0, 26.0));
            click(ui, cv, snap, (96.0, 134.0 + 48.0));
        });
    }
    for (name, dark) in [("dark", true), ("light", false)] {
        let mut plain = snapshot(true);
        plain.prefs.plain_surfaces = true;
        shot(&dir, &format!("prefs-plain-{name}"), &plain, blue, dark, 1.0, size, |ui, cv, snap| {
            click(ui, cv, snap, (562.0, 26.0));
            click(ui, cv, snap, (96.0, 134.0 + 48.0));
        });
    }
    shot(&dir, "prefs-keys-popup-dark",&snapshot(true), blue, true, 1.0, size, |ui, cv, snap| {
        click(ui, cv, snap, (562.0, 26.0));
        click(ui, cv, snap, (96.0, 230.0));
        click(ui, cv, snap, (330.0, 140.0));
    });
    shot(&dir, "prefs-keys-popup-settled", &snapshot(true), blue, true, 1.0, size, |ui, cv, snap| {
        click(ui, cv, snap, (562.0, 26.0));
        click(ui, cv, snap, (96.0, 230.0));
        click(ui, cv, snap, (330.0, 140.0));
        for k in 0..30 {
            let input = Input { mouse: (330.0, 200.0), dt: 0.05, now_ms: 11_000 + k * 50, wheel: if k == 5 { -1.0 } else { 0.0 }, ..Input::default() };
            ui.frame(cv, snap, &input);
        }
    });
    shot(&dir, "prefs-keys-light", &snapshot(true), blue, false, 1.0, size, |ui, cv, snap| {
        click(ui, cv, snap, (562.0, 26.0));
        click(ui, cv, snap, (96.0, 230.0));
    });
    shot(&dir, "connected-gray-light", &snapshot(true), blue, false, 1.0, size, nothing);
    let mut failing = snapshot(false);
    failing.failed = Some("b".into());
    shot(&dir, "waiting-failed-dark", &failing, blue, true, 1.0, size, nothing);
    menu(&dir, "menu-dark", &snapshot(true), blue, true);
    menu(&dir, "menu-light-waiting", &snapshot(false), blue, false);
    shot(&dir, "mic-popup-dark", &snapshot(true), blue, true, 1.0, size, |ui, cv, snap| click(ui, cv, snap, (150.0, 326.0)));
}

fn menu(dir: &str, name: &str, snap: &Snapshot, accent: [u8; 3], dark: bool) {
    let (w, h) = (MENU_W + 2.0 * MENU_SHADOW, MENU_H + 2.0 * MENU_SHADOW);
    let mut cv = Canvas::new(w as u32, h as u32, 1.0).unwrap();
    cv.set_lcd(true);
    let mut ui = Ui::new(palette(Some(accent), dark), &PT);
    let input = Input { mouse: (100.0, 150.0), ..Input::default() };
    ui.menu_frame(&mut cv, snap, &input);
    cv.pixmap().save_png(format!("{dir}/{name}.png")).unwrap();
}

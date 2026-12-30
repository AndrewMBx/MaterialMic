//! A strip of pictures of the phone joining (or leaving) its stand: `cargo run --example join -- DIR`.

use materialmic::app::*;
use materialmic::gfx::{Canvas, Rect};
use materialmic::store::Shortcut;
use materialmic::strings::PT;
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
        prefs: Prefs { shortcuts: vec![Shortcut { action: "toggle_mute".into(), mods: 3, key: 0x4D, enabled: true }, Shortcut { action: "toggle_noise".into(), mods: 3, key: 0x4E, enabled: true }, Shortcut { action: "disconnect".into(), mods: 0, key: 0, enabled: false }], close_to_tray: true, pc_name: String::new(), theme: 0, animations: true, classic_window: false, accent: None, send: Default::default(), plain_surfaces: false, scheme: 0, pc_gain: false, fx: Default::default(), tray_red: false, mute_sound: true, mute_vary: true, classic_sounds: false, link_sound: true, autostart: false , update_mode: materialmic::update::Mode::Notify, update_channel: Default::default() },
        version: "0.0.10",
        update: materialmic::update::Status::Idle, strong: Default::default(),
        pairing: None,
    }
}


fn main() {
    let dir0 = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    menu_strip(&dir0);
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    for (name, from, to, muted) in [("connect", false, true, false), ("disconnect", true, false, false), ("connect-muted", false, true, true), ("calling", false, true, false)] {
        let mut cv = Canvas::new(DEFAULT_SIZE.0 as u32, DEFAULT_SIZE.1 as u32, 1.0).unwrap();
        let mut ui = Ui::new(palette(Some([0x67, 0x50, 0xa4]), true), &PT);
        let mut input = Input { mouse: (-10.0, -10.0), dt: 1.0 / 60.0, ..Input::default() };
        let before = snapshot(from);
        for _ in 0..30 {
            input.now_ms += 16;
            ui.frame(&mut cv, &before, &input);
        }
        let mut after = snapshot(to);
        if let Some(p) = after.phone.as_mut() {
            p.muted = muted;
        }
        // "calling": the phone is called for half a second before it answers.
        if name == "calling" {
            let mut calling = snapshot(false);
            calling.trying = Some("a".into());
            let mut strip = tiny_skia::Pixmap::new(6 * 340, 200).unwrap();
            for k in 0..6 {
                for _ in 0..(if k == 0 { 2 } else { 24 }) {
                    input.now_ms += 33;
                    ui.frame(&mut cv, &calling, &input);
                }
                let crop = cv.pixmap().clone_rect(tiny_skia::IntRect::from_xywh(16, 56, 340, 200).unwrap()).unwrap();
                strip.draw_pixmap(k * 340, 0, crop.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
            }
            strip.save_png(format!("{dir}/join-calling-wait.png")).unwrap();
        }
        let marks = [0usize, 3, 6, 9, 12, 16, 22, 28, 34, 44];
        let mut sheet = tiny_skia::Pixmap::new(marks.len() as u32 * 340, 340).unwrap();
        let mut frame = 0;
        for (k, mark) in marks.iter().enumerate() {
            while frame <= *mark {
                input.now_ms += 16;
                ui.frame(&mut cv, &after, &input);
                frame += 1;
            }
            let crop = cv.pixmap().clone_rect(tiny_skia::IntRect::from_xywh(16, 56, 340, 340).unwrap()).unwrap();
            sheet.draw_pixmap(k as i32 * 340, 0, crop.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        }
        sheet.save_png(format!("{dir}/join-{name}.png")).unwrap();
    }
    // Muting: the button, every few frames.
    let mut cv = Canvas::new(DEFAULT_SIZE.0 as u32, DEFAULT_SIZE.1 as u32, 2.0).unwrap();
    let mut ui = Ui::new(palette(Some([0x67, 0x50, 0xa4]), true), &PT);
    let mut input = Input { mouse: (-10.0, -10.0), dt: 1.0 / 60.0, ..Input::default() };
    let on = snapshot(true);
    for _ in 0..30 {
        input.now_ms += 16;
        ui.frame(&mut cv, &on, &input);
    }
    let mut muted = snapshot(true);
    muted.phone.as_mut().unwrap().muted = true;
    let side = 150u32;
    let n = 12;
    let mut sheet = tiny_skia::Pixmap::new(n * side, side).unwrap();
    for k in 0..n {
        for _ in 0..3 {
            input.now_ms += 16;
            ui.frame(&mut cv, &muted, &input);
        }
        let crop = cv.pixmap().clone_rect(tiny_skia::IntRect::from_xywh(40, 100, side, side).unwrap()).unwrap();
        sheet.draw_pixmap((k * side) as i32, 0, crop.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    }
    sheet.save_png(format!("{dir}/join-mute.png")).unwrap();
    // And back: unmuting.
    for _ in 0..40 {
        input.now_ms += 16;
        ui.frame(&mut cv, &muted, &input);
    }
    let mut sheet = tiny_skia::Pixmap::new(n * side, side).unwrap();
    for k in 0..n {
        for _ in 0..3 {
            input.now_ms += 16;
            ui.frame(&mut cv, &on, &input);
        }
        let crop = cv.pixmap().clone_rect(tiny_skia::IntRect::from_xywh(40, 100, side, side).unwrap()).unwrap();
        sheet.draw_pixmap((k * side) as i32, 0, crop.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    }
    sheet.save_png(format!("{dir}/join-unmute.png")).unwrap();
    let _ = Rect::new(0.0, 0.0, 0.0, 0.0);
}

/// The tray menu while a phone connects and disconnects, and its list of phones.
#[allow(dead_code)]
pub fn menu_strip(dir: &str) {
    let (w, h) = ((MENU_W + 2.0 * MENU_SHADOW) as u32, (MENU_H + 2.0 * MENU_SHADOW) as u32);
    let mut cv = Canvas::new(w, h, 1.0).unwrap();
    let mut ui = Ui::new(palette(Some([0x67, 0x50, 0xa4]), true), &PT);
    let mut input = Input { mouse: (-10.0, -10.0), dt: 1.0 / 60.0, ..Input::default() };
    let off = snapshot(false);
    let on = snapshot(true);
    for _ in 0..40 {
        input.now_ms += 16;
        ui.menu_frame(&mut cv, &off, &input);
    }
    let marks = [0usize, 3, 6, 9, 12, 16, 24, 40];
    let mut sheet = tiny_skia::Pixmap::new(marks.len() as u32 * w, h).unwrap();
    let mut frame = 0usize;
    for (k, mark) in marks.iter().enumerate() {
        while frame <= *mark {
            input.now_ms += 16;
            ui.menu_frame(&mut cv, &on, &input);
            frame += 1;
        }
        sheet.draw_pixmap((k as u32 * w) as i32, 0, cv.pixmap().as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    }
    sheet.save_png(format!("{dir}/menu-connect.png")).unwrap();
    // Disconnect and the open list.
    let mut sheet = tiny_skia::Pixmap::new(marks.len() as u32 * w, h).unwrap();
    frame = 0;
    for (k, mark) in marks.iter().enumerate() {
        while frame <= *mark {
            input.now_ms += 16;
            ui.menu_frame(&mut cv, &off, &input);
            frame += 1;
        }
        sheet.draw_pixmap((k as u32 * w) as i32, 0, cv.pixmap().as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    }
    sheet.save_png(format!("{dir}/menu-disconnect.png")).unwrap();
}

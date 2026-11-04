//! Draws the logo in its states into one picture, to look at: `cargo run --example logo -- DIR`.

use materialmic::logo::{look, render, Pose};
use materialmic::theme::palette;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    std::fs::create_dir_all(&dir).unwrap();
    let states: [(&str, f32, f32, f32, f32); 6] = [
        ("cookie", 0.0, 0.0, 0.0, 0.0),
        ("cookie turned", 0.0, 0.5, 0.0, 0.0),
        ("halfway", 0.5, 0.2, 0.0, 0.0),
        ("sun", 1.0, 0.0, 0.0, 0.0),
        ("sun, bar half", 1.0, 0.0, 0.5, 0.5),
        ("muted", 1.0, 0.0, 1.0, 1.0),
    ];
    for (name, accent) in [("purple", None), ("green", Some([0x2e, 0x7d, 0x32]))] {
        for pink in [true, false] {
            let (cell, gap) = (200u32, 16u32);
            let mut sheet = Pixmap::new(gap + 6 * (cell + gap), 2 * (cell + gap) + gap + 2 * (cell + gap)).unwrap();
            let mut y = gap;
            for dark in [true, false] {
                let pal = palette(accent, dark);
                sheet_row(&mut sheet, &pal, dark, &states, y, cell, gap, pink);
                y += cell + gap;
                // The same, small (the other version of the speaker and camera).
                sheet_small(&mut sheet, &pal, &states, y, gap, pink);
                y += cell + gap;
            }
            let _ = name;
            sheet.save_png(format!("{dir}/logo-{name}-{}.png", if pink { "pink" } else { "red" })).unwrap();
        }
    }
}

fn bg(dark: bool) -> [u8; 4] {
    if dark { [0x1c, 0x1b, 0x1f, 255] } else { [0xff, 0xfb, 0xfe, 255] }
}

#[allow(clippy::too_many_arguments)]
fn sheet_row(sheet: &mut Pixmap, pal: &materialmic::theme::Palette, dark: bool, states: &[(&str, f32, f32, f32, f32)], y: u32, cell: u32, gap: u32, pink: bool) {
    let b = bg(dark);
    let mut p = tiny_skia::Paint::default();
    p.set_color_rgba8(b[0], b[1], b[2], 255);
    let rect = tiny_skia::Rect::from_xywh(0.0, y as f32 - gap as f32 / 2.0, sheet.width() as f32, (cell + gap) as f32 * 2.0).unwrap();
    sheet.fill_rect(rect, &p, Transform::identity(), None);
    for (i, (_, morph, angle, slash, mute)) in states.iter().enumerate() {
        let l = look(pal, *mute, pink);
        let pose = Pose { morph: *morph, angle: *angle, slash: *slash };
        let big = render(cell, true, &l, pose).unwrap();
        sheet.draw_pixmap((gap + i as u32 * (cell + gap)) as i32, y as i32, big.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }
}

fn sheet_small(sheet: &mut Pixmap, pal: &materialmic::theme::Palette, states: &[(&str, f32, f32, f32, f32)], y: u32, gap: u32, pink: bool) {
    for (i, (_, morph, angle, slash, mute)) in states.iter().enumerate() {
        let l = look(pal, *mute, pink);
        let pose = Pose { morph: *morph, angle: *angle, slash: *slash };
        for (k, size) in [64u32, 40, 32].into_iter().enumerate() {
            let small = render(size, false, &l, pose).unwrap();
            sheet.draw_pixmap((gap + i as u32 * 216) as i32, (y + [0, 80, 130][k]) as i32, small.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
    }
}

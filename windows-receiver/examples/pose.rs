//! The microphone icon in a few poses: `cargo run --example pose -- FILE`.
use materialmic::gfx::Canvas;
use materialmic::logo::{draw_mic_posed, MicPose};
fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "pose.png".into());
    let mut cv = Canvas::new(640, 140, 1.0).unwrap();
    cv.clear([30, 30, 40, 255]);
    let poses = [(1.0, 0.0), (0.84, 0.0), (1.0, 0.45), (1.0, 1.0), (1.0, 1.2)];
    for (i, (scale, loosen)) in poses.iter().enumerate() {
        draw_mic_posed(&mut cv, 60.0 + i as f32 * 120.0, 70.0, 88.0, [230, 220, 255, 255], 0.0, MicPose { tilt: 0.0, scale: *scale, loosen: *loosen, flat: 0.0 });
    }
    cv.pixmap().save_png(out).unwrap();
}

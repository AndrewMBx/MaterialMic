//! The tray icon, drawn in code: a white microphone on a teal rounded square.

/// RGBA pixels of a `size` x `size` icon.
pub fn rgba(size: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    let px = 1.0 / size as f32;
    for y in 0..size {
        for x in 0..size {
            let p = ((x as f32 + 0.5) * px, (y as f32 + 0.5) * px);
            // Teal rounded square.
            let bg = coverage(sd_round_box(p, (0.5, 0.5), (0.5, 0.5), 0.26), px);
            // Microphone: capsule, cradle (lower half ring), stem and base.
            let body = sd_capsule(p, (0.5, 0.25), (0.5, 0.42), 0.115);
            let ring = (dist(p, (0.5, 0.42)) - 0.215).abs() - 0.04;
            let cradle = if p.1 >= 0.42 { ring } else { f32::MAX };
            let stem = sd_capsule(p, (0.5, 0.62), (0.5, 0.76), 0.03);
            let base = sd_capsule(p, (0.37, 0.77), (0.63, 0.77), 0.03);
            let glyph = coverage(body.min(cradle).min(stem).min(base), px);
            let (r, g, b) = (
                lerp(0.0, 255.0, glyph),
                lerp(137.0, 255.0, glyph),
                lerp(123.0, 255.0, glyph),
            );
            out.extend_from_slice(&[r as u8, g as u8, b as u8, (bg * 255.0) as u8]);
        }
    }
    out
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// 1 inside the shape, 0 outside, soft over one pixel at the edge.
fn coverage(d: f32, px: f32) -> f32 {
    (0.5 - d / px).clamp(0.0, 1.0)
}

fn sd_capsule(p: (f32, f32), a: (f32, f32), b: (f32, f32), r: f32) -> f32 {
    let pa = (p.0 - a.0, p.1 - a.1);
    let ba = (b.0 - a.0, b.1 - a.1);
    let h = ((pa.0 * ba.0 + pa.1 * ba.1) / (ba.0 * ba.0 + ba.1 * ba.1)).clamp(0.0, 1.0);
    ((pa.0 - ba.0 * h).powi(2) + (pa.1 - ba.1 * h).powi(2)).sqrt() - r
}

fn sd_round_box(p: (f32, f32), center: (f32, f32), half: (f32, f32), r: f32) -> f32 {
    let q = ((p.0 - center.0).abs() - half.0 + r, (p.1 - center.1).abs() - half.1 + r);
    (q.0.max(0.0).powi(2) + q.1.max(0.0).powi(2)).sqrt() + q.0.max(q.1).min(0.0) - r
}

#[cfg(test)]
mod tests {
    #[test]
    fn icon_has_the_right_size_and_is_not_empty() {
        let pixels = super::rgba(32);
        assert_eq!(pixels.len(), 32 * 32 * 4);
        // The centre is the white microphone, the corner is transparent.
        let centre = &pixels[((16 * 32 + 16) * 4) as usize..][..4];
        assert!(centre[0] > 200 && centre[3] == 255);
        assert_eq!(pixels[3], 0);
    }
}

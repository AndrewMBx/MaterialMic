//! Writes `assets/icon.ico` from the program's own drawing of its icon (`icon::rgba`): the file the
//! build embeds in the exe, so the Start menu, the taskbar's pins and the installed apps list have it.
//! Run it again when the icon's drawing changes: `cargo run --example make_icon`.

use tiny_skia::Pixmap;

fn main() {
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 128, 256];
    let mut images: Vec<Vec<u8>> = Vec::new();
    for &size in &sizes {
        let rgba = materialmic::icon::rgba(size);
        let mut pixmap = Pixmap::new(size, size).expect("icon size");
        for (dst, px) in pixmap.pixels_mut().iter_mut().zip(rgba.chunks_exact(4)) {
            let a = px[3] as u32;
            let pm = |c: u8| ((c as u32 * a + 127) / 255) as u8;
            *dst = tiny_skia::PremultipliedColorU8::from_rgba(pm(px[0]), pm(px[1]), pm(px[2]), px[3]).unwrap();
        }
        images.push(pixmap.encode_png().expect("png"));
    }
    // ICO: a header, one entry per picture, then the pictures (PNG, as Windows allows since Vista).
    let mut out = vec![0u8, 0, 1, 0];
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len();
    for (&size, png) in sizes.iter().zip(&images) {
        let dim = if size >= 256 { 0 } else { size as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0, 1, 0, 32, 0]);
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += png.len();
    }
    for png in &images {
        out.extend_from_slice(png);
    }
    std::fs::write("assets/icon.ico", &out).expect("write assets/icon.ico");
    println!("wrote assets/icon.ico ({} bytes)", out.len());
}

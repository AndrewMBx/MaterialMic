//! The icon of the program (tray and window): the logo, in the brand's purple.

use crate::logo::{look, rgba as logo_rgba, Pose};
use crate::theme::palette;

/// RGBA pixels of a `size` x `size` icon.
pub fn rgba(size: u32) -> Vec<u8> {
    // The default accent is the brand purple; a dark tile with the cookie behind the phone.
    let look = look(&palette(None, true), 0.0);
    logo_rgba(size, size >= 64, &look, Pose { morph: 0.0, angle: 0.0, slash: 0.0 })
}

/// The same icon in the colors of `accent` (the program's accent color, or the brand purple).
pub fn rgba_for(size: u32, accent: Option<[u8; 3]>) -> Vec<u8> {
    let look = look(&palette(accent, true), 0.0);
    logo_rgba(size, size >= 64, &look, Pose { morph: 0.0, angle: 0.0, slash: 0.0 })
}

/// An .ico file with the icon in `accent` at the sizes Windows asks for. The pictures are plain
/// bitmaps (not PNG), so no image library is needed.
pub fn ico(accent: Option<[u8; 3]>) -> Vec<u8> {
    let sizes = [16u32, 24, 32, 48, 64, 256];
    let mut images: Vec<Vec<u8>> = Vec::new();
    for &size in &sizes {
        let rgba = rgba_for(size, accent);
        let n = size as usize;
        let mut img = Vec::with_capacity(40 + n * n * 4 + n * ((n + 31) / 32) * 4);
        img.extend_from_slice(&40u32.to_le_bytes());
        img.extend_from_slice(&(size as i32).to_le_bytes());
        // The height counts the picture and its mask.
        img.extend_from_slice(&((size * 2) as i32).to_le_bytes());
        img.extend_from_slice(&1u16.to_le_bytes());
        img.extend_from_slice(&32u16.to_le_bytes());
        img.extend_from_slice(&[0u8; 24]);
        // Rows go from the bottom up, in blue, green, red, alpha.
        for y in (0..n).rev() {
            for x in 0..n {
                let p = &rgba[(y * n + x) * 4..][..4];
                img.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
            }
        }
        img.extend(std::iter::repeat(0u8).take(n * ((n + 31) / 32) * 4));
        images.push(img);
    }
    let mut out = vec![0u8, 0, 1, 0];
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len();
    for (&size, img) in sizes.iter().zip(&images) {
        let dim = if size >= 256 { 0 } else { size as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0, 1, 0, 32, 0]);
        out.extend_from_slice(&(img.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += img.len();
    }
    for img in &images {
        out.extend_from_slice(img);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_ico_has_every_size_and_follows_the_accent() {
        let red = super::ico(Some([200, 40, 40]));
        let purple = super::ico(None);
        assert_eq!(&red[..4], &[0, 0, 1, 0]);
        assert_eq!(u16::from_le_bytes([red[4], red[5]]), 6);
        assert_ne!(red, purple);
        // The size of the file is what the entries say.
        let last = 6 + 16 * 5;
        let len = u32::from_le_bytes(red[last + 8..last + 12].try_into().unwrap()) as usize;
        let at = u32::from_le_bytes(red[last + 12..last + 16].try_into().unwrap()) as usize;
        assert_eq!(at + len, red.len());
    }

    #[test]
    fn icon_has_the_right_size_and_is_not_empty() {
        let pixels = super::rgba(32);
        assert_eq!(pixels.len(), 32 * 32 * 4);
        // The centre is the light phone, the corner is transparent.
        let centre = &pixels[((16 * 32 + 16) * 4) as usize..][..4];
        assert!(centre[0] > 200 && centre[3] == 255);
        assert_eq!(pixels[3], 0);
    }
}

//! The icon of the program (tray and window): the logo, in the brand's purple.

use crate::logo::{look, rgba as logo_rgba, Pose};
use crate::theme::palette;

/// RGBA pixels of a `size` x `size` icon.
pub fn rgba(size: u32) -> Vec<u8> {
    // The default accent is the brand purple; a dark tile with the cookie behind the phone.
    let look = look(&palette(None, true), 0.0, true);
    logo_rgba(size, size >= 64, &look, Pose { morph: 0.0, angle: 0.0, slash: 0.0 })
}

#[cfg(test)]
mod tests {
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

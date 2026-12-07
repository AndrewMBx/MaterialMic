//! Colors. The whole palette comes from one color (the Windows accent) and light or dark.

use crate::gfx::Color;

#[derive(Clone, Copy, PartialEq)]
pub struct Palette {
    pub dark: bool,
    /// The accent color this palette was made from (before the style turned it into the palette).
    pub seed: [u8; 3],
    pub primary: Color,
    pub on_primary: Color,
    pub primary_container: Color,
    pub on_primary_container: Color,
    pub secondary_container: Color,
    pub on_secondary_container: Color,
    pub surface: Color,
    pub card: Color,
    pub card_high: Color,
    pub on_surface: Color,
    pub on_surface_variant: Color,
    pub outline: Color,
    pub error: Color,
    pub error_container: Color,
    pub on_error_container: Color,
    pub scrim: Color,
    /// The logo's purples: tones 30, 40, 80 and 90 of the accent color.
    pub logo: [Color; 4],
}

impl Palette {
    /// A palette part of the way (`t` from 0 to 1) from `self` to `to`.
    pub fn blend(&self, to: &Palette, t: f32) -> Palette {
        let t = t.clamp(0.0, 1.0);
        let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
        let l = |a: Color, b: Color| [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2]), m(a[3], b[3])];
        Palette {
            dark: to.dark,
            seed: to.seed,
            primary: l(self.primary, to.primary),
            on_primary: l(self.on_primary, to.on_primary),
            primary_container: l(self.primary_container, to.primary_container),
            on_primary_container: l(self.on_primary_container, to.on_primary_container),
            secondary_container: l(self.secondary_container, to.secondary_container),
            on_secondary_container: l(self.on_secondary_container, to.on_secondary_container),
            surface: l(self.surface, to.surface),
            card: l(self.card, to.card),
            card_high: l(self.card_high, to.card_high),
            on_surface: l(self.on_surface, to.on_surface),
            on_surface_variant: l(self.on_surface_variant, to.on_surface_variant),
            outline: l(self.outline, to.outline),
            error: l(self.error, to.error),
            error_container: l(self.error_container, to.error_container),
            on_error_container: l(self.on_error_container, to.on_error_container),
            scrim: l(self.scrim, to.scrim),
            logo: [l(self.logo[0], to.logo[0]), l(self.logo[1], to.logo[1]), l(self.logo[2], to.logo[2]), l(self.logo[3], to.logo[3])],
        }
    }
}

/// The accent color of Material Mic when Windows gives none: the logo's purple.
pub const DEFAULT_ACCENT: [u8; 3] = [0x67, 0x50, 0xa4];

/// How light an sRGB color looks (OKLab lightness, 0 to 1).
pub fn lightness(rgb: [u8; 3]) -> f32 {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (lin(rgb[0]), lin(rgb[1]), lin(rgb[2]));
    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s
}

/// Hue (degrees) and chroma of an sRGB color, in the OKLCH color space.
pub fn hue_chroma(rgb: [u8; 3]) -> (f32, f32) {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (lin(rgb[0]), lin(rgb[1]), lin(rgb[2]));
    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let b2 = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
    ((b2.atan2(a).to_degrees() + 360.0) % 360.0, a.hypot(b2))
}

fn oklch_to_linear(l: f32, c: f32, h: f32) -> [f32; 3] {
    let (a, b) = (c * h.to_radians().cos(), c * h.to_radians().sin());
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    [
        4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_94 * s3,
        -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_4 * s3,
        -0.004_196_086 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3,
    ]
}

/// A color from OKLCH. If it does not fit in sRGB, it gets less colorful until it does.
pub fn oklch(l: f32, c: f32, h: f32) -> Color {
    let mut c = c;
    let mut rgb = oklch_to_linear(l, c, h);
    for _ in 0..24 {
        if rgb.iter().all(|v| (-0.0005..=1.0005).contains(v)) {
            break;
        }
        c *= 0.9;
        rgb = oklch_to_linear(l, c, h);
    }
    if c <= 0.0 {
        // No color: the three channels are the same (no rounding error making it faintly tinted).
        rgb = [rgb[1]; 3];
    }
    let enc = |v: f32| {
        let v = v.clamp(0.0, 1.0);
        let s = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (s * 255.0).round() as u8
    };
    [enc(rgb[0]), enc(rgb[1]), enc(rgb[2]), 255]
}

/// The same color (same lightness and same chroma) with its hue turned by `degrees`: how the
/// palette's other accents are made from the one the person chose, so they always go together.
/// A gray stays gray.
pub fn rotate_hue(c: Color, degrees: f32) -> Color {
    let rgb = [c[0], c[1], c[2]];
    let (h, chroma) = hue_chroma(rgb);
    let mut out = oklch(lightness(rgb), chroma, h + degrees);
    out[3] = c[3];
    out
}

/// Below this chroma an accent has no color of its own: it is a gray (or black, or white).
const NEUTRAL_CHROMA: f32 = 0.02;

pub fn palette(accent: Option<[u8; 3]>, dark: bool) -> Palette {
    palette_with(accent, dark, false)
}

/// The palette; with `plain` only the buttons and other marks of the accent have its color, and
/// the surfaces and the text are gray.
pub fn palette_with(accent: Option<[u8; 3]>, dark: bool, plain: bool) -> Palette {
    palette_styled(accent, dark, plain, 0)
}

/// The styles of color (as in Material You): how one accent color becomes a whole palette.
pub const SCHEMES: usize = 5;
/// 0 Tonal (the usual), 1 Vibrant (stronger colors), 2 Expressive (the main color is the accent, richer; the soft
/// fills lean to the next hue and the surfaces are warmer and more tinted), 3 Neutral (the accent only whispers),
/// 4 Monochrome.
pub fn palette_styled(accent: Option<[u8; 3]>, dark: bool, plain: bool, scheme: u8) -> Palette {
    let seed = accent.unwrap_or(DEFAULT_ACCENT);
    let (seed_h, c0) = hue_chroma(seed);
    let scheme = scheme.min(SCHEMES as u8 - 1);
    // The hue of the main color; the surfaces and the soft fills keep the accent's.
    let h = seed_h;
    // (on the dark theme a hue that far away turns into a muddy wine: it leans less)
    let hs = if scheme == 2 { (seed_h + if dark { 30.0 } else { 50.0 }) % 360.0 } else { seed_h };
    let hn = if scheme == 2 { (seed_h + 12.0) % 360.0 } else { seed_h };
    // A gray accent makes a gray app: how light the gray was chosen decides how light the main
    // color is, within what reads well on the theme (a "black" is dark gray on the dark theme
    // and a "white" is light gray on the light one).
    let neutral = c0 < NEUTRAL_CHROMA || scheme == 4;
    let gray = if scheme == 4 { 0.0 } else { (seed[0] as f32 + seed[1] as f32 + seed[2] as f32) / 765.0 };
    // A gray is chosen as it looks on the light theme: on the dark one it is turned around (what
    // was black becomes white), so the app keeps standing out from its background.
    let gray = if dark { 1.0 - gray } else { gray };
    let c = if neutral {
        0.0
    } else {
        match scheme {
            1 => (c0 * 1.3).clamp(0.14, 0.24),
            2 => (c0 * 1.15).clamp(0.12, 0.21),
            3 => (c0 * 0.3).clamp(0.02, 0.045),
            _ => c0.clamp(0.06, 0.15),
        }
    };
    // How much color the surfaces and the text take (a vibrant one tints them more, a neutral one hardly).
    let tint = match scheme {
        1 => 2.4,
        2 => 4.4,
        3 => 0.5,
        _ => 1.0,
    };
    let t = |l: f32, k: f32| oklch(l, c * k, h);
    let n = |l: f32, chroma: f32| oklch(l, if neutral || plain { 0.0 } else { chroma * tint }, hn);
    // The soft fills behind selected and idle buttons: gray too when the surfaces are plain.
    let soft = |l: f32, k: f32| if plain || neutral { oklch(l, 0.0, hs) } else { oklch(l, c * k * match scheme { 1 => 1.4, 2 if dark => 1.7, 2 => 2.4, _ => 1.0 }, hs) };
    // The brightness chosen in the color picker moves the main color a little up or down; the
    // logo's purple and the colors to choose from are the middle.
    let shift = if neutral || seed == DEFAULT_ACCENT {
        0.0
    } else {
        ((lightness(seed) - 0.6) * 0.5).clamp(-0.08, 0.08)
    };
    let primary_l = match (neutral, dark) {
        (false, true) => 0.80 + shift,
        (false, false) => 0.50 + shift,
        (true, true) => 0.58 + 0.39 * gray,
        (true, false) => 0.18 + 0.40 * gray,
    };
    // Text on the main color: dark on a light one, light on a dark one.
    let on_main = |normal: Color| if neutral { oklch(if primary_l > 0.62 { 0.20 } else { 0.99 }, 0.0, h) } else { normal };
    // Lightness and color of the logo's purples (tones 30, 40, 80, 90), as in the design.
    let logo = if neutral {
        // The logo is a tile in the main color (a black tile for black, a white one for white),
        // with the glyph in the opposite tone; muted, it is the other way around.
        let tile = primary_l;
        let dark_tile = tile <= 0.62;
        let ink = if dark_tile { 0.96 } else { 0.20 };
        let blob = if dark_tile { tile + 0.10 } else { tile - 0.10 };
        let ink_blob = if dark_tile { 0.86 } else { 0.30 };
        let g = |l: f32| oklch(l, 0.0, h);
        if dark {
            [g(tile), g(blob), g(ink_blob), g(ink)]
        } else {
            [g(ink), g(ink_blob), g(blob), g(tile)]
        }
    } else {
        [t(0.41, 1.03), t(0.496, 1.0), t(0.835, 0.73), t(0.918, 0.37)]
    };
    if dark {
        Palette {
            dark,
            seed,
            primary: t(primary_l, 1.0),
            on_primary: on_main(t(0.27, 0.8)),
            primary_container: t(0.38, 0.8),
            on_primary_container: t(0.92, 0.4),
            secondary_container: soft(0.36, 0.25),
            on_secondary_container: soft(0.90, 0.2),
            surface: n(0.19, 0.012),
            card: n(0.235, 0.015),
            card_high: n(0.285, 0.017),
            on_surface: n(0.92, 0.01),
            on_surface_variant: n(0.78, 0.015),
            outline: n(0.62, 0.02),
            error: oklch(0.78, 0.13, 25.0),
            error_container: oklch(0.36, 0.10, 25.0),
            on_error_container: oklch(0.92, 0.04, 25.0),
            scrim: [0, 0, 0, 150],
            logo,
        }
    } else {
        Palette {
            dark,
            seed,
            primary: t(primary_l, 1.0),
            on_primary: on_main(n(0.99, 0.005)),
            primary_container: t(0.90, 0.55),
            on_primary_container: t(0.28, 0.9),
            secondary_container: soft(0.91, 0.22),
            on_secondary_container: soft(0.30, 0.3),
            surface: n(0.985, 0.006),
            card: n(0.95, 0.012),
            card_high: n(0.92, 0.015),
            on_surface: n(0.22, 0.02),
            on_surface_variant: n(0.43, 0.02),
            outline: n(0.58, 0.02),
            error: oklch(0.52, 0.19, 27.0),
            error_container: oklch(0.91, 0.06, 25.0),
            on_error_container: oklch(0.30, 0.10, 25.0),
            scrim: [0, 0, 0, 100],
            logo,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_color_keeps_its_lightness_and_a_gray_stays_gray() {
        let c = palette(Some([0x00, 0x78, 0xd4]), false).primary_container;
        let turned = rotate_hue(c, 120.0);
        assert!((lightness([c[0], c[1], c[2]]) - lightness([turned[0], turned[1], turned[2]])).abs() < 0.02);
        assert!((hue_chroma([turned[0], turned[1], turned[2]]).0 - hue_chroma([c[0], c[1], c[2]]).0).abs() > 60.0);
        assert_eq!(rotate_hue(c, 0.0).iter().zip(c.iter()).filter(|(a, b)| (**a as i32 - **b as i32).abs() > 2).count(), 0);
        let gray = palette(Some([0, 0, 0]), true).primary;
        let g = rotate_hue(gray, 90.0);
        assert!(g[0] == g[1] && g[1] == g[2]);
    }

    #[test]
    fn every_style_keeps_the_text_readable_and_monochrome_is_gray() {
        let l = |c: Color| lightness([c[0], c[1], c[2]]);
        for scheme in 0..SCHEMES as u8 {
            for dark in [false, true] {
                for seed in [None, Some([0x1a, 0x73, 0xe8]), Some([0x2e, 0x7d, 0x32]), Some([0xd3, 0x2f, 0x2f])] {
                    let p = palette_styled(seed, dark, false, scheme);
                    assert!((l(p.on_surface) - l(p.surface)).abs() > 0.5, "scheme {scheme} dark {dark}");
                    assert!((l(p.on_primary) - l(p.primary)).abs() > 0.35, "scheme {scheme} dark {dark}");
                    assert!((l(p.on_primary_container) - l(p.primary_container)).abs() > 0.4, "scheme {scheme} dark {dark}");
                }
            }
        }
        let mono = palette_styled(Some([0x1a, 0x73, 0xe8]), false, false, 4);
        for c in [mono.primary, mono.primary_container, mono.surface, mono.card] {
            assert!(c[0] == c[1] && c[1] == c[2]);
        }
        // Tonal is what the app always had.
        assert!(palette_styled(None, false, false, 0) == palette(None, false));
    }

    #[test]
    fn blue_accent_has_a_blue_hue() {
        let (h, c) = hue_chroma([0x00, 0x78, 0xd4]);
        assert!((240.0..275.0).contains(&h), "hue {h}");
        assert!(c > 0.1);
    }

    #[test]
    fn a_gray_accent_makes_a_gray_app_that_follows_the_theme() {
        let gray = |c: Color| c[0] == c[1] && c[1] == c[2];
        let lum = |c: Color| c[0] as i32;
        for dark in [false, true] {
            let (black, white) = (palette(Some([0, 0, 0]), dark), palette(Some([255, 255, 255]), dark));
            for p in [black, white] {
                assert!(gray(p.primary) && gray(p.surface) && gray(p.card) && gray(p.on_primary));
                // The text on the main color can be read.
                assert!((lum(p.primary) - lum(p.on_primary)).abs() > 90, "{dark} {:?} {:?}", p.primary, p.on_primary);
            }
            // On the light theme black is dark; on the dark theme it turns into white.
            assert_eq!(lum(black.primary) < lum(white.primary), !dark);
        }
        // The same "black" is lighter on the dark theme (it has to stand out from the dark card).
        assert!(lum(palette(Some([0, 0, 0]), true).primary) > lum(palette(Some([0, 0, 0]), false).primary));
        // The logo follows the chosen gray too.
        let tile = |c: [u8; 3], dark: bool| crate::logo::look(&palette(Some(c), dark), 0.0).bg[0] as i32;
        assert!(tile([0, 0, 0], false) < 90 && tile([240, 240, 240], false) > tile([0, 0, 0], false));
        assert!(tile([0, 0, 0], true) > 200);
        // A color keeps its color.
        assert!(!gray(palette(Some([0x1a, 0x73, 0xe8]), false).primary));
    }

    #[test]
    fn plain_surfaces_are_gray_and_the_accent_stays_on_the_buttons() {
        let gray = |c: Color| c[0] == c[1] && c[1] == c[2];
        for dark in [false, true] {
            let tinted = palette_with(Some([0x1a, 0x73, 0xe8]), dark, false);
            let plain = palette_with(Some([0x1a, 0x73, 0xe8]), dark, true);
            assert!(!gray(tinted.card) && !gray(tinted.secondary_container));
            for c in [plain.surface, plain.card, plain.card_high, plain.on_surface, plain.outline, plain.secondary_container] {
                assert!(gray(c), "{c:?}");
            }
            assert!(!gray(plain.primary) && plain.primary == tinted.primary);
        }
    }

    #[test]
    fn every_tone_is_a_valid_opaque_color() {
        for accent in [[255, 0, 0], [255, 255, 0], [0, 255, 0], [128, 128, 128], [0, 0, 0]] {
            for dark in [false, true] {
                let p = palette(Some(accent), dark);
                for c in [p.primary, p.surface, p.card, p.on_surface] {
                    assert_eq!(c[3], 255);
                }
                // Text must be readable on the card.
                let lum = |c: Color| c[0] as i32 * 3 + c[1] as i32 * 6 + c[2] as i32;
                assert!((lum(p.on_surface) - lum(p.card)).abs() > 1000);
            }
        }
    }
}

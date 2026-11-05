//! The icon of the tray and the taskbar: the logo, following what the microphone does and the
//! colors of the app. It has no window to draw in, so it keeps its own little state.

use crate::logo::{self, Look, Pose, Spin};
use crate::theme::Palette;

/// What the icon should show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wish {
    /// A phone is connected and not muted: the cookie turns.
    pub live: bool,
    /// A phone is connected and muted: the bar is drawn.
    pub muted: bool,
    /// Animations are off: it only changes, it does not move.
    pub still: bool,
}

/// A value that glides to its target without bouncing (the same spring the window uses).
#[derive(Clone, Copy, Default)]
struct Spring {
    x: f32,
    v: f32,
}

impl Spring {
    /// Returns whether it is still moving.
    fn step(&mut self, target: f32, stiffness: f32, dt: f32) -> bool {
        if (target - self.x).abs() < 0.003 && self.v.abs() < 0.02 {
            self.x = target;
            self.v = 0.0;
            return false;
        }
        let damping = 2.0 * stiffness.sqrt();
        let steps = (dt * 240.0).ceil().clamp(1.0, 24.0) as u32;
        let h = dt / steps as f32;
        for _ in 0..steps {
            self.v += (stiffness * (target - self.x) - damping * self.v) * h;
            self.x += self.v * h;
        }
        true
    }
}

pub struct Beacon {
    spin: Spin,
    morph: Spring,
    slash: Spring,
    mute: Spring,
    /// How many times muting changed (the bar goes on in the same direction, see `logo::span`).
    changes: f32,
    muted: bool,
    started: bool,
}

impl Default for Beacon {
    fn default() -> Self {
        Beacon { spin: Spin::default(), morph: Spring::default(), slash: Spring::default(), mute: Spring::default(), changes: 0.0, muted: false, started: false }
    }
}

impl Beacon {
    /// Moves by `dt` seconds toward what is wished. Returns true while something still moves, so
    /// the caller knows to ask again soon.
    pub fn step(&mut self, dt: f32, wish: Wish) -> bool {
        let dt = dt.clamp(0.001, 0.25);
        let morph_to = if wish.live { 0.0 } else { 1.0 };
        let mute_to = if wish.muted { 1.0 } else { 0.0 };
        if !self.started {
            // The first picture shows the state at once.
            self.started = true;
            self.muted = wish.muted;
            self.changes = mute_to;
            self.morph.x = morph_to;
            self.slash.x = mute_to;
            self.mute.x = mute_to;
        }
        if wish.muted != self.muted {
            self.muted = wish.muted;
            self.changes += 1.0;
        }
        if wish.still {
            self.spin = Spin::default();
            self.morph.x = morph_to;
            self.slash.x = self.changes;
            self.mute.x = mute_to;
            return false;
        }
        let (turning, gliding) = self.spin.step(dt, wish.live, false);
        let a = self.morph.step(morph_to, 60.0, dt);
        let b = self.slash.step(self.changes, 170.0, dt);
        let c = self.mute.step(mute_to, 120.0, dt);
        turning || gliding || a || b || c
    }

    pub fn pose(&self) -> Pose {
        Pose { morph: self.morph.x, angle: self.spin.angle, slash: self.slash.x }
    }

    /// How the icon looks now, in the colors of `pal` (`other` is the opposite theme).
    pub fn look(&self, pal: &Palette, other: &Palette, red: bool) -> Look {
        logo::look_for_icon(pal, other, self.mute.x, red)
    }

    /// The icon as `px` x `px` pixels (red, green, blue, alpha, not premultiplied).
    pub fn rgba(&self, px: u32, pal: &Palette, other: &Palette, red: bool) -> Vec<u8> {
        logo::rgba(px, px >= 64, &self.look(pal, other, red), self.pose())
    }

    /// How it looks when everything has come to rest, turned at no angle: for icons that should
    /// not move (the taskbar's), and a number that changes whenever that picture would.
    pub fn resting(&self, wish: Wish, pal: &Palette, other: &Palette, red: bool) -> (Look, Pose, u64) {
        let mute = if wish.muted { 1.0 } else { 0.0 };
        let look = logo::look_for_icon(pal, other, mute, red);
        let pose = Pose { morph: if wish.live { 0.0 } else { 1.0 }, angle: 0.0, slash: if wish.muted { 1.0 } else { 0.0 } };
        let mut key: u64 = 0xcbf2_9ce4_8422_2325;
        for c in [look.bg, look.blob, look.glyph, look.detail, look.slash] {
            for b in c {
                key = (key ^ b as u64).wrapping_mul(0x100_0000_01b3);
            }
        }
        key = (key ^ wish.live as u64 ^ (wish.muted as u64) << 1).wrapping_mul(0x100_0000_01b3);
        (look, pose, key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pal(dark: bool) -> Palette {
        crate::theme::palette(None, dark)
    }

    #[test]
    fn it_turns_while_live_and_comes_to_rest_when_muted() {
        let mut b = Beacon::default();
        let live = Wish { live: true, muted: false, still: false };
        assert!(b.step(0.05, live));
        let first = b.pose().angle;
        assert!(b.step(0.05, live));
        assert_ne!(first, b.pose().angle, "it turns");
        let muted = Wish { live: false, muted: true, still: false };
        let mut frames = 0;
        while b.step(0.05, muted) {
            frames += 1;
            assert!(frames < 200, "it never came to rest");
        }
        let p = b.pose();
        assert!(p.morph > 0.99 && (p.slash - 1.0).abs() < 0.01, "{p:?}");
        // Unmuting goes on in the same direction: the phase passes 1 and goes to 2.
        let live = Wish { live: true, muted: false, still: false };
        b.step(0.05, live);
        assert!(b.pose().slash > 1.0);
    }

    #[test]
    fn muted_is_red_or_the_opposite_theme_as_chosen() {
        let (dark, light) = (pal(true), pal(false));
        let mut b = Beacon::default();
        b.step(0.05, Wish { live: false, muted: true, still: true });
        let inverted = b.look(&dark, &light, false);
        let normal_light = logo::look_for_icon(&light, &dark, 0.0, false);
        assert_eq!(inverted, normal_light);
        let red = b.look(&dark, &light, true);
        assert_ne!(red, inverted);
        assert!(red.bg[0] > 0xE0 && red.bg[1] > 0xC0, "a light red tile on a dark theme: {:?}", red.bg);
    }

    #[test]
    fn the_icon_has_the_size_asked_for() {
        let mut b = Beacon::default();
        b.step(0.05, Wish { live: true, muted: false, still: false });
        for px in [16, 20, 24, 32, 48] {
            assert_eq!(b.rgba(px, &pal(true), &pal(false), false).len(), (px * px * 4) as usize);
        }
    }

    #[test]
    fn the_resting_icon_changes_with_the_state_and_the_colors() {
        let b = Beacon::default();
        let (d, l) = (pal(true), pal(false));
        let live = Wish { live: true, muted: false, still: false };
        let muted = Wish { live: false, muted: true, still: false };
        let a = b.resting(live, &d, &l, false).2;
        assert_ne!(a, b.resting(muted, &d, &l, false).2);
        assert_ne!(a, b.resting(live, &l, &d, false).2);
        assert_eq!(a, b.resting(live, &d, &l, false).2);
    }
}

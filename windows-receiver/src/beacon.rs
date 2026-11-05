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

/// How much the icon is moving, which says how often it needs a new picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// Nothing moves.
    Still,
    /// Only the steady turning of the cookie.
    Spinning,
    /// The shape, the bar or the colors are changing: smooth steps are needed.
    Changing,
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
    /// Moves by `dt` seconds toward what is wished and says how much it is moving, so the caller
    /// knows how soon to ask again.
    pub fn step(&mut self, dt: f32, wish: Wish) -> Motion {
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
            return Motion::Still;
        }
        let (turning, gliding) = self.spin.step(dt, wish.live, false);
        let a = self.morph.step(morph_to, 60.0, dt);
        let b = self.slash.step(self.changes, 170.0, dt);
        let c = self.mute.step(mute_to, 120.0, dt);
        if gliding || a || b || c {
            Motion::Changing
        } else if turning {
            Motion::Spinning
        } else {
            Motion::Still
        }
    }

    pub fn pose(&self) -> Pose {
        Pose { morph: self.morph.x, angle: self.spin.angle, slash: self.slash.x }
    }

    /// How the icon looks now, in the colors of `pal`.
    pub fn look(&self, pal: &Palette, red: bool) -> Look {
        logo::look_for_icon(pal, self.mute.x, red)
    }

    /// The icon as `px` x `px` pixels (red, green, blue, alpha, not premultiplied).
    pub fn rgba(&self, px: u32, pal: &Palette, red: bool) -> Vec<u8> {
        logo::rgba(px, px >= 64, &self.look(pal, red), self.pose())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pal(dark: bool) -> Palette {
        crate::theme::palette(None, dark)
    }

    fn busy(m: Motion) -> bool {
        m != Motion::Still
    }

    #[test]
    fn it_turns_while_live_and_comes_to_rest_when_muted() {
        let mut b = Beacon::default();
        let live = Wish { live: true, muted: false, still: false };
        assert_eq!(b.step(0.05, live), Motion::Spinning);
        let first = b.pose().angle;
        b.step(0.05, live);
        assert_ne!(first, b.pose().angle, "it turns");
        let muted = Wish { live: false, muted: true, still: false };
        assert_eq!(b.step(0.05, muted), Motion::Changing, "the change is smooth, in steps");
        let mut frames = 0;
        while busy(b.step(0.05, muted)) {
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
        let dark = pal(true);
        let mut b = Beacon::default();
        b.step(0.05, Wish { live: false, muted: true, still: true });
        let inverted = b.look(&dark, false);
        assert_eq!(inverted, logo::look(&pal(false), 0.0));
        let red = b.look(&dark, true);
        assert_ne!(red, inverted);
        assert!(red.bg[0] > 0xE0 && red.bg[1] > 0xC0, "a light red tile on a dark theme: {:?}", red.bg);
    }

    #[test]
    fn the_icon_has_the_size_asked_for() {
        let mut b = Beacon::default();
        b.step(0.05, Wish { live: true, muted: false, still: false });
        for px in [16, 20, 24, 32, 48] {
            assert_eq!(b.rgba(px, &pal(true), false).len(), (px * px * 4) as usize);
        }
    }
}

// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! The title's animation (0), as the design's keyframes have it: the two hands come in from both sides and meet in
//! the middle of the window, the joined hands swell once, a ring spreads from them and fades, the hands rise to their
//! place and shrink to their size at rest, and then the name and 「インストールする」 come in from below. [`frame`]
//! says where each part is at a moment of it, for the program to draw.

use std::time::Duration;

pub const DURATION: Duration = Duration::from_millis(2900);

/// The logo's size at rest, in px.
pub const LOGO: f32 = 184.;
/// The ring's size before it spreads, in px.
pub const RING: f32 = 253.;

// The moments of the keyframes, as fractions of DURATION.
const HANDS_MOVE: f32 = 0.1724;
const HANDS_MEET: f32 = 0.4138;
const SWELL: f32 = 0.445;
const SETTLE: f32 = 0.476;
const RISE: f32 = 0.6207;
const AT_REST: f32 = 0.862;
const RING_GONE: f32 = 0.603;
const NAME_IN: (f32, f32) = (0.7759, 0.9483);
const BUTTON_IN: (f32, f32) = (0.8276, 1.);

/// The logo's size and how far below its place at rest it is, before it rises: in the middle of the design's window.
const START_SCALE: f32 = 1.526;
const SWELL_SCALE: f32 = 1.595;
const START_DROP: f32 = 103.4;
/// How far each hand starts from the middle.
const HANDS_APART: f32 = 402.;
/// How far the name and the button come up from.
const COME_UP: f32 = 12.;

/// Where the title's parts are at a moment. Lengths are in px, the hands' in px of the logo at rest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// The logo's size, as a multiple of [`LOGO`].
    pub logo_scale: f32,
    /// How far below its place at rest the logo's middle is.
    pub logo_drop: f32,
    /// How far each hand is from its place: the left one to the left, the right one to the right.
    pub hands_apart: f32,
    /// The ring's size, as a multiple of [`RING`].
    pub ring_scale: f32,
    pub ring_opacity: f32,
    pub name_opacity: f32,
    /// How far below its place at rest the name is.
    pub name_drop: f32,
    pub button_opacity: f32,
    pub button_drop: f32,
}

/// CSS's `cubic-bezier(x1, y1, x2, y2)` at `x`, from 0 to 1.
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    if x <= 0. {
        return 0.;
    }
    if x >= 1. {
        return 1.;
    }
    let curve = |a: f32, b: f32, t: f32| {
        let u = 1. - t;
        3. * u * u * t * a + 3. * u * t * t * b + t * t * t
    };
    // x of the curve grows with t (x1 and x2 are within 0 and 1), so halving finds the t of x.
    let (mut low, mut high) = (0f32, 1f32);
    for _ in 0..32 {
        let middle = (low + high) / 2.;
        if curve(x1, x2, middle) < x {
            low = middle;
        } else {
            high = middle;
        }
    }
    curve(y1, y2, (low + high) / 2.)
}

/// `cubic-bezier(.65, 0, .35, 1)`: the swell, and the rise.
fn in_out(x: f32) -> f32 {
    cubic_bezier(0.65, 0., 0.35, 1., x)
}

/// `cubic-bezier(.55, 0, .85, .35)`: the hands, faster as they meet.
fn quickening(x: f32) -> f32 {
    cubic_bezier(0.55, 0., 0.85, 0.35, x)
}

/// `cubic-bezier(.33, 1, .68, 1)`: the ring, and what comes in.
fn out(x: f32) -> f32 {
    cubic_bezier(0.33, 1., 0.68, 1., x)
}

/// From `from` to `to` while `t` goes from `start` to `end`, eased.
fn tween(t: f32, (start, end): (f32, f32), (from, to): (f32, f32), ease: fn(f32) -> f32) -> f32 {
    let progress = ((t - start) / (end - start)).clamp(0., 1.);
    from + (to - from) * ease(progress)
}

/// The title at `t`, from 0 (the start) to 1 (all at rest).
pub fn frame(t: f32) -> Frame {
    let t = t.clamp(0., 1.);
    let logo_scale = if t < SWELL {
        tween(t, (HANDS_MEET, SWELL), (START_SCALE, SWELL_SCALE), in_out)
    } else if t < SETTLE {
        tween(t, (SWELL, SETTLE), (SWELL_SCALE, START_SCALE), in_out)
    } else {
        tween(t, (RISE, AT_REST), (START_SCALE, 1.), in_out)
    };
    let (ring_scale, ring_opacity) = if t < HANDS_MEET {
        (1., 0.)
    } else {
        (
            tween(t, (HANDS_MEET, RING_GONE), (1., 1.89), out),
            tween(t, (HANDS_MEET, RING_GONE), (1., 0.), out),
        )
    };
    Frame {
        logo_scale,
        logo_drop: tween(t, (RISE, AT_REST), (START_DROP, 0.), in_out),
        hands_apart: tween(t, (HANDS_MOVE, HANDS_MEET), (HANDS_APART, 0.), quickening),
        ring_scale,
        ring_opacity,
        name_opacity: tween(t, NAME_IN, (0., 1.), out),
        name_drop: tween(t, NAME_IN, (COME_UP, 0.), out),
        button_opacity: tween(t, BUTTON_IN, (0., 1.), out),
        button_drop: tween(t, BUTTON_IN, (COME_UP, 0.), out),
    }
}

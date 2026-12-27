// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The wheel: a touch panel of any shape as a click wheel. The ring is
//! every point from `RING` outwards around the centre, the corners of a
//! square or a rectangle included; circling on it turns the wheel.
//!
//! | touch | event |
//! |---|---|
//! | tap, anywhere: the finger never leaves the dead zone, released within `TAP_MAX_MS` | `Select`, on release |
//! | from the ring, circling clockwise / anticlockwise | `Next` / `Prev`, a step per `NOTCH` of angle |
//! | from the ring's left side through the centre (r < `BACK_IN`) to the right side | `Back`, on release |
//! | from inside the ring, a drag; a hold in the dead zone | nothing |
//!
//! The wheel follows the angle around the centre whatever the radius, once
//! grabbed: circling, a finger wanders (r 59 to 146, measured on the
//! Sunton's 240 x 240). The first step one notch from the touch-down; a
//! step back only `HYSTERESIS` inside a notch. A touch that comes within
//! `BACK_IN` of the centre stops the wheel until the lift (circling came no
//! closer than 59): the angle's flip across the centre gives no steps.
//! Started on the ring within `BACK_SECTOR` of 9 o'clock and lifted at r >=
//! `BACK_OUT` within `BACK_SECTOR` of 3 o'clock, it gives `Back`: left to
//! right, as the back swipe of iOS, Android and Wear OS.
//!
//! The geometry is the panel's, constants at compile time ([`Geometry`]):
//! no configuration in RAM, the radii scaled at compile time; the
//! orientation a quarter turn n, angle = (angle + n × 90°) mod 360°.
//! Coordinates in display pixels, y down: a mirror is the touch driver's
//! (a wrong mirror turns clockwise into `Prev`).
//!
//! The angle and the radius by a CORDIC ([`polar`]): shifts and adds, as
//! many steps as the panel resolves. The touch reports whole pixels: at
//! the ring's inner edge one pixel is an angle of 1/RING radian, and the
//! CORDIC stops when its last step is finer ([`steps`]: 7 at r 64, within
//! 1°). Integer only, no multiply or divide at run time. Feed a sample
//! every 10 ms while touched: a CST816D updates the position every 13 ms,
//! and a fast turn (600°/s) would cross several notches in a report of
//! 30 ms.

use crate::Nav;
use core::marker::PhantomData;

/// An angle: 1/16 degree.
pub const DEG: i16 = 16;
/// A full turn.
pub const FULL: i16 = 360 * DEG;

/// The panel's geometry: display pixels, angles in 1/16 degree ([`DEG`]),
/// milliseconds. The centre has no default; the rest are those measured
/// on the Sunton ESP32-2424S012 (240 x 240, 1.28 inch).
pub trait Geometry {
    /// the centre of the panel
    const CX: i16;
    const CY: i16;
    /// the orientation: the angle turned by n quarter turns clockwise,
    /// angle = (angle + n × 90°) mod 360° (0 to 3), for a touch panel
    /// mounted turned against the display; turning the wheel is the same in
    /// every orientation, the sides of the back swipe are not
    const ORIENTATION: u8 = 0;
    /// a touch from this radius outwards grabs the wheel (64: 48 dp on a
    /// 1.28-inch panel); also the accuracy of the angle ([`steps`])
    const RING: i16 = 64;
    /// the angle of a step: 15°, 24 a turn, the detent of Samsung's bezel
    const NOTCH: i16 = 15 * DEG;
    /// a step back only this far inside a notch
    const HYSTERESIS: i16 = 3 * DEG;
    /// a touch this close to the centre stops the wheel: the back swipe
    const BACK_IN: i16 = 30;
    /// the back swipe: the least radius of the lift
    const BACK_OUT: i16 = 40;
    /// the back swipe: the start within this angle of 9 o'clock, the lift
    /// within it of 3 o'clock
    const BACK_SECTOR: i16 = 45 * DEG;
    /// square dead zone half-width: a tap never leaves it
    const DEAD_ZONE: i16 = 15;
    /// a touch held longer is no tap
    const TAP_MAX_MS: u16 = 700;
}

/// atan(2^-i) in 1/16 degree: the CORDIC's angles, rounded to the unit.
/// The tenth is 0.11° (1.8 units); an eleventh would be 0.9 units, its
/// rounding as large as its angle: no more accuracy.
const ATAN: [i16; 10] = [720, 425, 225, 114, 57, 29, 14, 7, 4, 2];

/// The CORDIC steps for a ring from radius r, from the size of a pixel.
/// After n steps the angle is off by at most the last step's angle,
/// atan(2^-(n-1)), about 2^-(n-1) radian; at radius r that is
/// r · 2^-(n-1) pixels along the circle. The touch reports whole pixels,
/// so a finer angle tells nothing more: the steps stop at the first n
/// where r · 2^-(n-1) <= 1 pixel, n = ceil(log2 r) + 1. The ring's inner
/// edge, the smallest radius the wheel starts from, sets it: r 64, 7
/// steps, 64 / 64 = 1 pixel, 0.9°; r 128, 8 steps. Further out the same
/// angle is more pixels, but the finger turns the angle, not the pixels.
/// At most the table's 10 (r up to 512).
pub const fn steps(r: i16) -> usize {
    let mut n = 0;
    while n < 9 && (1i32 << n) < r as i32 {
        n += 1;
    }
    n + 1
}

/// The angle and the size of (dx, dy), y down, by a CORDIC of n steps
/// ([`steps`]): shifts and adds only. The angle clockwise from 3 o'clock
/// in 1/16 degree, 0 to 5759; the size the radius times [`gain`]`(n)`.
///
/// The input in 1/2^(n-1) pixel (shifted left n - 1 bits): step i adds the
/// vector shifted right i bits, and at the last step, i = n - 1, the shift
/// still keeps whole pixels; without it the shifts would round away the
/// small steps' turns. The error: the last step's angle, atan(2^-(n-1)),
/// about a pixel at the ring's inner edge, plus the table's rounding; at 7
/// steps within 0.97°, measured against f64 (tests/wheel.rs). The same
/// point gives the same angle every time: the notches slightly uneven,
/// never a flicker.
#[inline(always)]
pub fn polar(dx: i16, dy: i16, n: usize) -> (i16, i32) {
    let s = n.saturating_sub(1);
    let (mut x, mut y) = ((dx as i32) << s, (dy as i32) << s);
    if x == 0 && y == 0 {
        return (0, 0);
    }
    // into the right half: the CORDIC turns at most 99°
    let mut a: i32 = 0;
    if x < 0 {
        x = -x;
        y = -y;
        a = (FULL / 2) as i32;
    }
    let mut i = 0;
    while i < n && i < ATAN.len() {
        let (xs, ys) = (x >> i, y >> i);
        let t = ATAN[i] as i32;
        if y > 0 {
            x += ys;
            y -= xs;
            a += t;
        } else {
            x -= ys;
            y += xs;
            a -= t;
        }
        i += 1;
    }
    if a < 0 {
        a += FULL as i32;
    } else if a >= FULL as i32 {
        a -= FULL as i32;
    }
    (a as i16, x)
}

/// A radius r in the scale of the size of [`polar`] with n steps: r times
/// 2^(n - 1) times the CORDIC's gain, 1.6468 (26981 / 2^14); at compile
/// time.
pub const fn gain(r: i16, n: usize) -> i32 {
    let s = if n > 0 { n - 1 } else { 0 };
    ((((r as i64) << s) * 26981) >> 14) as i32
}

/// Whether angle a lies within w of angle c, around the turn.
fn near(a: i16, c: i16, w: i16) -> bool {
    let mut d = a - c;
    if d > FULL / 2 {
        d -= FULL;
    } else if d <= -FULL / 2 {
        d += FULL;
    }
    d.abs() <= w
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Idle,
    /// inside the dead zone
    Pressed,
    /// the wheel grabbed
    Turn,
    /// from the ring's left side through the centre
    Back,
    /// nothing more until the release
    Wait,
}

/// The state of a touch on the wheel of panel G.
pub struct TouchWheel<G: Geometry> {
    state: State,
    x0: i16,
    y0: i16,
    t0: u16,
    /// the last sample while touched
    x1: i16,
    y1: i16,
    /// the angle turned since the touch-down, the last angle, the notches
    /// crossed and the boundary of that notch (NOTCH times the notches)
    acc: i32,
    last_a: i16,
    pos: i32,
    edge: i32,
    /// the touch started on the ring's left side
    left: bool,
    _g: PhantomData<G>,
}

impl<G: Geometry> Default for TouchWheel<G> {
    fn default() -> Self {
        Self::new()
    }
}

impl<G: Geometry> TouchWheel<G> {
    /// the CORDIC's steps, from the ring
    const N: usize = steps(G::RING);
    /// the orientation, an angle
    const TURN: i16 = (G::ORIENTATION % 4) as i16 * 90 * DEG;
    /// the radii in the scale of polar()'s size
    const RING_SIZE: i32 = gain(G::RING, Self::N);
    const BACK_IN_SIZE: i32 = gain(G::BACK_IN, Self::N);
    const BACK_OUT_SIZE: i32 = gain(G::BACK_OUT, Self::N);
    const CHECK: () = {
        assert!(G::NOTCH > 0 && G::HYSTERESIS >= 0 && G::HYSTERESIS < G::NOTCH, "touch-nav: 0 <= HYSTERESIS < NOTCH");
        assert!(G::BACK_IN < G::RING, "touch-nav: BACK_IN inside the ring");
        assert!(G::ORIENTATION < 4, "touch-nav: ORIENTATION 0 to 3 quarter turns");
    };

    pub const fn new() -> Self {
        let () = Self::CHECK;
        TouchWheel {
            state: State::Idle,
            x0: 0,
            y0: 0,
            t0: 0,
            x1: 0,
            y1: 0,
            acc: 0,
            last_a: 0,
            pos: 0,
            edge: 0,
            left: false,
            _g: PhantomData,
        }
    }

    /// Forget any touch in progress (e.g. on a screen change).
    pub fn reset(&mut self) {
        self.state = State::Idle;
    }

    /// The angle, turned by the orientation, and the size of (x, y) around
    /// the centre.
    fn polar(x: i16, y: i16) -> (i16, i32) {
        let (a, m) = polar(x.wrapping_sub(G::CX), y.wrapping_sub(G::CY), Self::N);
        let a = a + Self::TURN;
        (if a >= FULL { a - FULL } else { a }, m)
    }

    /// One sample: touched or not, the position in display pixels, a free-
    /// running millisecond counter. At most one event.
    pub fn update(&mut self, down: bool, x: i16, y: i16, now: u16) -> Option<(Nav, u8)> {
        if !down {
            let ev = match self.state {
                State::Pressed if now.wrapping_sub(self.t0) < G::TAP_MAX_MS => Some((Nav::Select, 1)),
                State::Back => {
                    let (a, m) = Self::polar(self.x1, self.y1);
                    (m >= Self::BACK_OUT_SIZE && near(a, 0, G::BACK_SECTOR)).then_some((Nav::Back, 1))
                }
                _ => None,
            };
            self.state = State::Idle;
            return ev;
        }
        self.x1 = x;
        self.y1 = y;
        match self.state {
            State::Idle => {
                self.x0 = x;
                self.y0 = y;
                self.t0 = now;
                self.state = State::Pressed;
                None
            }
            State::Pressed => {
                let (ax, ay) = (x.wrapping_sub(self.x0).unsigned_abs(), y.wrapping_sub(self.y0).unsigned_abs());
                if ax.max(ay) <= G::DEAD_ZONE as u16 {
                    if now.wrapping_sub(self.t0) >= G::TAP_MAX_MS {
                        self.state = State::Wait; // a long press: nothing
                    }
                    return None;
                }
                self.grab(x, y)
            }
            State::Turn => self.turn(x, y),
            State::Back | State::Wait => None,
        }
    }

    /// Out of the dead zone: from the ring, the wheel grabbed, its angle
    /// from the touch-down; else nothing until the release.
    fn grab(&mut self, x: i16, y: i16) -> Option<(Nav, u8)> {
        let (a0, m0) = Self::polar(self.x0, self.y0);
        if m0 < Self::RING_SIZE {
            self.state = State::Wait;
            return None;
        }
        self.left = near(a0, FULL / 2, G::BACK_SECTOR);
        self.last_a = a0;
        self.acc = 0;
        self.pos = 0;
        self.edge = 0;
        self.state = State::Turn;
        self.turn(x, y)
    }

    /// The wheel follows the angle; the notches crossed in this sample, one
    /// event. Near the centre: the wheel stopped until the release, a back
    /// swipe if the touch started on the left.
    fn turn(&mut self, x: i16, y: i16) -> Option<(Nav, u8)> {
        let (a, m) = Self::polar(x, y);
        if m < Self::BACK_IN_SIZE {
            self.state = if self.left { State::Back } else { State::Wait };
            return None;
        }
        let mut d = (a - self.last_a) as i32;
        let half = (FULL / 2) as i32;
        if d > half {
            d -= FULL as i32;
        } else if d <= -half {
            d += FULL as i32;
        }
        self.acc += d;
        self.last_a = a;
        // notch k at k notches from the touch-down; out of notch 0 one notch
        // either way, back over a boundary only HYSTERESIS beyond it
        let (n, h) = (G::NOTCH as i32, G::HYSTERESIS as i32);
        let old = self.pos;
        loop {
            let up = if self.pos >= 0 { self.edge + n } else { self.edge + h };
            if self.acc < up {
                break;
            }
            self.pos += 1;
            self.edge += n;
        }
        loop {
            let down = if self.pos <= 0 { self.edge - n } else { self.edge - h };
            if self.acc > down {
                break;
            }
            self.pos -= 1;
            self.edge -= n;
        }
        let delta = self.pos - old;
        if delta == 0 {
            return None;
        }
        let k = delta.unsigned_abs().min(255) as u8;
        Some((if delta > 0 { Nav::Next } else { Nav::Prev }, k))
    }
}

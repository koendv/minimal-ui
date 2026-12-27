// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! A single-touch panel (a CST816S/T/D, or any other) as navigation events
//! for a menu on a small MCU: a port of `touch_nav.c` (~/src/touch_nav,
//! TOUCH_NAV.md there: the design, the rates and why).
//!
//! | touch | event |
//! |---|---|
//! | tap: the finger never leaves the dead zone, released within `tap_max_ms` | `Select`, on release |
//! | drag down / up | `Next` / `Prev`: first step at once, then auto-repeat, at most ~5.5 /s |
//! | drag right / left | `Inc` / `Dec`: first step at once, then auto-repeat, at most 10 /s; step 1, then `step_mid`, `step_big` held at full deflection |
//! | a long swipe right from the left edge | `Back`, on release |
//! | hold in the dead zone | nothing (not a tap either) |
//!
//! Two ways of dragging, by `Config::repeat`:
//! - auto-repeat (true): the finger is a joystick around the touch-down
//!   point: the distance sets the rate, pulling back brakes, crossing the
//!   start point reverses; a flick gives exactly one step;
//! - position (false): the finger is a wheel with notches: each notch
//!   crossed along the locked axis is a step, back the other way a step
//!   back; holding still does nothing; nothing depends on time. The first
//!   notch is the edge of the dead zone; the spacing of the next ones from
//!   `notches_x` / `notches_y` (the last value onwards); a step back only
//!   `hysteresis` pixels inside a notch, so a resting finger on a notch
//!   does not flicker. The event carries the notches crossed in that
//!   sample: (Inc, 2) for two.
//!
//! The back swipe: a touch that starts in the left band (x < 2 × margin_x)
//! and leaves the dead zone gives no steps; released after moving at least
//! `back_travel` pixels to the right, more sideways than vertical, it gives
//! `Back`: from the left edge, as Apple Watch and Wear OS go back. A tap in
//! the left band is still a tap. The margins are the strips at the borders
//! a finger cannot reach, measured on the panel. A distance, not the other
//! edge: in a natural swipe the finger leaves the glass before it (measured
//! from the right edge, the first design: x 65..104 of 240).
//!
//! Two changes from `touch_nav.c`: the long press gives nothing (there it
//! gives BACK), and the back swipe is new.
//!
//! Or the wheel ([`TouchWheel`], wheel.rs): the panel of any shape as a
//! click wheel, circling, a tap and a back swipe through the centre. The
//! drags or the wheel: the application's choice at compile time, by the
//! type it names, `TouchNav` with a `Config` or `TouchWheel` with a
//! `Geometry`; only the one named is linked.
//!
//! Integer maths only: compares, adds, subtracts and shifts; no multiply,
//! no divide (CH32V003, RV32EC). Time: a free-running 16-bit millisecond
//! counter, wrap-safe. Feed a sample every 20–40 ms while touched, and one
//! on release; coordinates in display pixels.

#![no_std]

mod wheel;
pub use wheel::{DEG, FULL, Geometry, TouchWheel, gain, polar, steps};

/// A navigation event.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Nav {
    Select,
    Back,
    /// the finger moved down (y increasing)
    Next,
    /// the finger moved up
    Prev,
    /// the finger moved right (x increasing)
    Inc,
    /// the finger moved left
    Dec,
}

/// The panel and the tunables: pixels and milliseconds.
#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// the ideal size of the panel, in display pixels
    pub width: i16,
    pub height: i16,
    /// the strips at the left and right, and at the top and bottom, a
    /// finger cannot reach
    pub margin_x: i16,
    pub margin_y: i16,
    /// square dead zone half-width (about 2 mm)
    pub dead_zone: i16,
    /// the back swipe: the least travel to the right from the left band
    pub back_travel: i16,
    /// true: auto-repeat while dragging; false: a step per notch crossed
    pub repeat: bool,
    /// position mode: the spacing of the notches after the first,
    /// horizontal and vertical, pixels; the last value onwards
    pub notches_x: [u8; 6],
    pub notches_y: [u8; 6],
    /// position mode: a step back only this far inside a notch
    pub hysteresis: i16,
    /// a touch held longer is no tap
    pub tap_max_ms: u16,
    /// the least gap after the first step: one step per flick
    pub first_ms: u16,
    /// the fastest Next / Prev
    pub menu_min_ms: u16,
    /// speed band width: 1 << band_shift pixels
    pub band_shift: u8,
    /// the repeat interval per speed band, from the dead zone outwards
    pub band_ms: [u16; 5],
    /// Inc / Dec step sizes held at full deflection, and after how many
    /// steps there
    pub step_mid: u8,
    pub step_big: u8,
    pub mid_after: u8,
    pub big_after: u8,
}

impl Config {
    /// The defaults of touch_nav.c, for a 240 x 280 panel with margins of
    /// 14 and 6 pixels (the P169H002-CTP, measured).
    pub const DEFAULT: Config = Config {
        width: 240,
        height: 280,
        margin_x: 14,
        margin_y: 6,
        dead_zone: 15,
        back_travel: 96,
        repeat: true,
        notches_x: [24, 16, 16, 12, 12, 12],
        notches_y: [32; 6],
        hysteresis: 4,
        tap_max_ms: 700,
        first_ms: 300,
        menu_min_ms: 180,
        band_shift: 4,
        band_ms: [400, 250, 170, 120, 100],
        step_mid: 10,
        step_big: 100,
        mid_after: 10,
        big_after: 25,
    };
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Idle,
    /// inside the dead zone
    Pressed,
    /// axis locked
    Drag,
    /// started in the left band and left the dead zone
    BackSwipe,
    /// held too long for a tap: nothing more until release
    WaitRelease,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    X,
    Y,
}

const OUTER_BAND: u8 = 4;

/// The state of a touch.
pub struct TouchNav {
    cfg: Config,
    state: State,
    axis: Axis,
    /// steps since the direction (re)started, saturates at 255
    reps: u8,
    /// steps taken in the outer band, saturates at 255
    boost: u8,
    /// -1, 0, +1 along the locked axis
    dir: i8,
    x0: i16,
    y0: i16,
    t0: u16,
    t_last: u16,
    /// the last sample while touched
    x1: i16,
    y1: i16,
    /// position mode: the notches crossed, signed, and the distance of
    /// that notch from the start (0 at none)
    pos: i16,
    edge: i16,
}

fn abs16(v: i16) -> u16 {
    v.unsigned_abs()
}

impl TouchNav {
    pub const fn new(cfg: Config) -> Self {
        TouchNav {
            cfg,
            state: State::Idle,
            axis: Axis::X,
            reps: 0,
            boost: 0,
            dir: 0,
            x0: 0,
            y0: 0,
            t0: 0,
            t_last: 0,
            x1: 0,
            y1: 0,
            pos: 0,
            edge: 0,
        }
    }

    /// Forget any touch in progress (e.g. on a screen change).
    pub fn reset(&mut self) {
        self.state = State::Idle;
    }

    fn band_of(&self, dist: u16) -> u8 {
        let dz = self.cfg.dead_zone as u16;
        if dist <= dz {
            return 0;
        }
        let b = (dist - dz) >> self.cfg.band_shift;
        if b < OUTER_BAND as u16 { b as u8 } else { OUTER_BAND }
    }

    fn step(&mut self, now: u16) -> (Nav, u8) {
        let c = &self.cfg;
        let ev = match self.axis {
            Axis::X => {
                let n = if self.boost >= c.big_after {
                    c.step_big
                } else if self.boost >= c.mid_after {
                    c.step_mid
                } else {
                    1
                };
                (if self.dir > 0 { Nav::Inc } else { Nav::Dec }, n)
            }
            Axis::Y => (if self.dir > 0 { Nav::Next } else { Nav::Prev }, 1),
        };
        self.t_last = now;
        self.reps = self.reps.saturating_add(1);
        ev
    }

    /// One sample: touched or not, the position in display pixels, a free-
    /// running millisecond counter. At most one event.
    pub fn update(&mut self, down: bool, x: i16, y: i16, now: u16) -> Option<(Nav, u8)> {
        let c = self.cfg;
        let dx = x.wrapping_sub(self.x0);
        let dy = y.wrapping_sub(self.y0);
        if !down {
            let ev = match self.state {
                State::Pressed if now.wrapping_sub(self.t0) < c.tap_max_ms => Some((Nav::Select, 1)),
                State::BackSwipe => {
                    let (right, ay) = (self.x1.wrapping_sub(self.x0), abs16(self.y1.wrapping_sub(self.y0)));
                    if right >= c.back_travel && right as u16 > ay { Some((Nav::Back, 1)) } else { None }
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
                let (ax, ay) = (abs16(dx), abs16(dy));
                let m = ax.max(ay); // square dead zone
                let dz = c.dead_zone as u16;
                if m <= dz {
                    if now.wrapping_sub(self.t0) >= c.tap_max_ms {
                        // the long press: nothing (touch_nav.c: BACK)
                        self.state = State::WaitRelease;
                    }
                    return None;
                }
                if self.x0 < c.margin_x << 1 {
                    // from the left band: a back swipe, no steps
                    self.state = State::BackSwipe;
                    return None;
                }
                self.axis = if ax > ay << 1 {
                    Axis::X // clearly horizontal: |dx| > 2|dy|
                } else if ay > ax << 1 {
                    Axis::Y // clearly vertical
                } else if m > dz << 1 {
                    if ax > ay { Axis::X } else { Axis::Y } // diagonal but far
                } else {
                    return None; // diagonal and close: wait
                };
                self.dir = 0;
                self.pos = 0;
                self.edge = 0;
                self.state = State::Drag;
                if !c.repeat {
                    return self.notch(dx, dy);
                }
                self.drag(dx, dy, now) // the first step on this sample
            }
            State::Drag if !c.repeat => self.notch(dx, dy),
            State::Drag => self.drag(dx, dy, now),
            State::BackSwipe | State::WaitRelease => None,
        }
    }

    /// Position mode: the distance from notch k (k >= 1) to notch k + 1,
    /// from the table of the locked axis, the last entry onwards.
    fn spacing(&self, k: i16) -> i16 {
        let t = if self.axis == Axis::X { &self.cfg.notches_x } else { &self.cfg.notches_y };
        let i = (k - 1) as usize;
        let i = if i < t.len() { i } else { t.len() - 1 };
        t[i].max(1) as i16
    }

    /// Position mode: the notch position follows the finger along the
    /// locked axis, with hysteresis inwards; the notches crossed in this
    /// sample, one event. Kept incrementally: each notch step adds or
    /// subtracts one spacing (adds only: no multiply, also not one the
    /// compiler would make of a loop).
    fn notch(&mut self, dx: i16, dy: i16) -> Option<(Nav, u8)> {
        let d = if self.axis == Axis::X { dx } else { dy };
        let h = self.cfg.hysteresis;
        let first = self.cfg.dead_zone + 1;
        let old = self.pos;
        // inwards: back over notches the finger left, by more than h
        while self.pos != 0 {
            let a = if self.pos > 0 { d } else { -d };
            if a >= self.edge - h {
                break;
            }
            let k = self.pos.abs();
            self.edge = if k == 1 { 0 } else { self.edge - self.spacing(k - 1) };
            self.pos -= self.pos.signum();
        }
        // outwards: over the notches the finger reached
        loop {
            if self.pos == 0 {
                if d >= first {
                    self.pos = 1;
                } else if -d >= first {
                    self.pos = -1;
                } else {
                    break;
                }
                self.edge = first;
                continue;
            }
            let a = if self.pos > 0 { d } else { -d };
            let next = self.edge + self.spacing(self.pos.abs());
            if a < next || self.pos.abs() >= 255 {
                break;
            }
            self.edge = next;
            self.pos += self.pos.signum();
        }
        let delta = self.pos - old;
        if delta == 0 {
            return None;
        }
        let n = delta.unsigned_abs().min(255) as u8;
        let up = delta > 0;
        Some(match self.axis {
            Axis::X => (if up { Nav::Inc } else { Nav::Dec }, n),
            Axis::Y => (if up { Nav::Next } else { Nav::Prev }, n),
        })
    }

    fn drag(&mut self, dx: i16, dy: i16, now: u16) -> Option<(Nav, u8)> {
        let c = self.cfg;
        let d = if self.axis == Axis::X { dx } else { dy };
        let neutral = c.dead_zone >> 1;
        let mut dir = self.dir;
        if dir == 0 {
            dir = if d > c.dead_zone {
                1
            } else if d < -c.dead_zone {
                -1
            } else {
                0
            };
        } else if (if dir > 0 { d } else { d.wrapping_neg() }) < neutral {
            dir = 0; // back to the centre, or crossed over
        }
        if dir != self.dir {
            // started, stopped or reversed
            self.dir = dir;
            self.reps = 0;
            self.boost = 0;
            if dir != 0 {
                return Some(self.step(now)); // the first step at once
            }
            return None;
        }
        if dir == 0 {
            return None;
        }
        let band = self.band_of(abs16(d));
        let mut wait = c.band_ms[band as usize]; // re-evaluated every sample
        if band < OUTER_BAND {
            self.boost = 0; // pulled back: small steps again
        }
        if self.reps == 1 && wait < c.first_ms {
            wait = c.first_ms;
        }
        if self.axis == Axis::Y && wait < c.menu_min_ms {
            wait = c.menu_min_ms;
        }
        if now.wrapping_sub(self.t_last) >= wait {
            if band == OUTER_BAND {
                self.boost = self.boost.saturating_add(1);
            }
            return Some(self.step(now));
        }
        None
    }
}

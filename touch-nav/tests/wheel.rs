// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The wheel: a notch of 15° with 3° of hysteresis, a tap anywhere, the
//! back swipe from the left side through the centre to the right; on the
//! Sunton's 240 x 240, on a 240 x 280 and turned a quarter; the CORDIC
//! against f64.

use touch_nav::{DEG, FULL, Geometry, Nav, TouchWheel, gain, polar, steps};

/// the Sunton: 240 x 240, the defaults
struct Sunton;
impl Geometry for Sunton {
    const CX: i16 = 120;
    const CY: i16 = 120;
}

/// samples every 10 ms; the events, with their counts
struct T<G: Geometry = Sunton> {
    nav: TouchWheel<G>,
    now: u16,
    log: Vec<(Nav, u8)>,
}

impl T {
    fn new() -> T {
        T::on()
    }
}

impl<G: Geometry> T<G> {
    fn on() -> T<G> {
        T { nav: TouchWheel::new(), now: 0, log: vec![] }
    }
    fn s(&mut self, down: bool, x: i16, y: i16) -> &mut Self {
        self.now = self.now.wrapping_add(10);
        if let Some(e) = self.nav.update(down, x, y, self.now) {
            self.log.push(e);
        }
        self
    }
    /// the point at radius r, angle a degrees clockwise from 3 o'clock
    fn at(&mut self, r: f64, a: f64) -> &mut Self {
        let (s, c) = a.to_radians().sin_cos();
        self.s(true, (G::CX as f64 + r * c).round() as i16, (G::CY as f64 + r * s).round() as i16)
    }
    /// from angle a to b, in steps of 3°, at radius r(angle)
    fn arc(&mut self, a: f64, b: f64, r: impl Fn(f64) -> f64) -> &mut Self {
        let n = ((b - a).abs() / 3.0).ceil() as usize;
        for i in 0..=n {
            let t = a + (b - a) * i as f64 / n as f64;
            self.at(r(t), t);
        }
        self
    }
    fn release(&mut self) -> &mut Self {
        self.s(false, 0, 0)
    }
    /// the steps: Next counted up, Prev down
    fn net(&self) -> i32 {
        self.log
            .iter()
            .map(|&(e, n)| match e {
                Nav::Next => n as i32,
                Nav::Prev => -(n as i32),
                _ => panic!("not a step: {e:?}"),
            })
            .sum()
    }
}

#[test]
fn cordic_against_f64() {
    let mut worst_a = 0.0f64;
    let mut worst_m = 0.0f64;
    for dy in -150i16..=150 {
        for dx in -150i16..=150 {
            let r = (dx as f64).hypot(dy as f64);
            if r < 4.0 {
                continue;
            }
            let (a, m) = polar(dx, dy, 7);
            assert!((0..FULL).contains(&a));
            let want = (dy as f64).atan2(dx as f64).to_degrees().rem_euclid(360.0);
            let mut e = (a as f64 / DEG as f64 - want).abs();
            if e > 180.0 {
                e = 360.0 - e;
            }
            worst_a = worst_a.max(e);
            worst_m = worst_m.max((m as f64 / (64.0 * 1.6468 * r) - 1.0).abs());
        }
    }
    assert!(worst_a < 1.0, "angle off by {worst_a:.2}°");
    assert!(worst_m < 0.03, "size off by {:.1} %", 100.0 * worst_m);
    assert_eq!(steps(64), 7);
    assert_eq!(gain(64, 7), 6745);
}

#[test]
fn tap_anywhere_selects() {
    for (x, y) in [(120, 120), (125, 112), (220, 120), (120, 20)] {
        let mut t = T::new();
        t.s(true, x, y).s(true, x + 2, y - 1).release();
        assert_eq!(t.log, [(Nav::Select, 1)], "tap at {x}, {y}");
    }
}

#[test]
fn a_turn_clockwise_is_24_steps() {
    let mut t = T::new();
    t.arc(0.0, 360.0, |_| 100.0).release();
    assert_eq!(t.net(), 24);
    assert!(t.log.iter().all(|&(e, _)| e == Nav::Next));
}

#[test]
fn a_turn_anticlockwise_is_24_steps_back() {
    let mut t = T::new();
    t.arc(90.0, -270.0, |_| 100.0).release();
    assert_eq!(t.net(), -24);
    assert!(t.log.iter().all(|&(e, _)| e == Nav::Prev));
}

#[test]
fn the_first_step_at_one_notch() {
    let mut t = T::new();
    t.arc(0.0, 14.0, |_| 100.0);
    assert_eq!(t.net(), 0);
    t.at(100.0, 15.5);
    assert_eq!(t.net(), 1);
}

#[test]
fn hysteresis_on_the_way_back() {
    let mut t = T::new();
    // one step at 15°; back to 13°: within 3° of the boundary, no step
    t.arc(0.0, 16.0, |_| 100.0).at(100.0, 14.0).at(100.0, 13.0);
    assert_eq!(t.log, [(Nav::Next, 1)]);
    // beyond 12°: a step back
    t.at(100.0, 11.0);
    assert_eq!(t.log, [(Nav::Next, 1), (Nav::Prev, 1)]);
    // forward again: the boundary at 15° once more
    t.at(100.0, 14.5);
    assert_eq!(t.log.len(), 2);
    t.at(100.0, 15.5);
    assert_eq!(t.net(), 1);
}

#[test]
fn several_notches_in_one_sample() {
    let mut t = T::new();
    t.at(100.0, 0.0).at(100.0, 5.0).at(100.0, 47.0);
    assert_eq!(t.log, [(Nav::Next, 3)]);
}

#[test]
fn the_radius_wanders_while_circling() {
    // 59 to 119 px, as measured, 17 turns: 408 steps, past 255
    let mut t = T::new();
    t.arc(0.0, 17.0 * 360.0, |a| 89.0 + 30.0 * (a / 50.0).to_radians().sin().signum() * (a / 7.0).to_radians().sin().abs()).release();
    assert_eq!(t.net(), 17 * 24);
}

#[test]
fn from_inside_the_ring_nothing() {
    let mut t = T::new();
    t.arc(0.0, 90.0, |_| 50.0).release();
    assert!(t.log.is_empty());
}

/// a straight line from (x0, y0) to (x1, y1), 4 px a sample
fn line<G: Geometry>(t: &mut T<G>, x0: f64, y0: f64, x1: f64, y1: f64) {
    let n = ((x1 - x0).hypot(y1 - y0) / 4.0).ceil() as usize;
    for i in 0..=n {
        let f = i as f64 / n as f64;
        t.s(true, (x0 + (x1 - x0) * f).round() as i16, (y0 + (y1 - y0) * f).round() as i16);
    }
}

#[test]
fn back_from_left_through_the_centre_to_right() {
    let mut t = T::new();
    line(&mut t, 20.0, 120.0, 200.0, 120.0);
    t.release();
    assert_eq!(t.log, [(Nav::Back, 1)]);
}

#[test]
fn back_with_a_slant() {
    // from 10 o'clock-ish to 4 o'clock-ish: within 45° of 9 and 3
    let mut t = T::new();
    line(&mut t, 30.0, 80.0, 205.0, 165.0);
    t.release();
    assert_eq!(t.log, [(Nav::Back, 1)]);
}

#[test]
fn back_lifted_short_of_the_far_side() {
    let mut t = T::new();
    line(&mut t, 20.0, 120.0, 150.0, 120.0); // lifted at r 30
    t.release();
    assert!(t.log.is_empty());
}

#[test]
fn not_back_right_to_left() {
    let mut t = T::new();
    line(&mut t, 220.0, 120.0, 40.0, 120.0);
    t.release();
    assert!(t.log.is_empty());
}

#[test]
fn not_back_top_to_bottom() {
    let mut t = T::new();
    line(&mut t, 120.0, 20.0, 120.0, 200.0);
    t.release();
    assert!(t.log.is_empty());
}

#[test]
fn through_the_centre_stops_the_wheel() {
    // a step on the ring, then through the centre: the flip of the angle
    // gives no steps, nor does circling after it
    let mut t = T::new();
    t.arc(0.0, 20.0, |_| 100.0);
    assert_eq!(t.log, [(Nav::Next, 1)]);
    line(&mut t, 214.0, 154.0, 120.0, 125.0);
    t.arc(200.0, 400.0, |_| 100.0).release();
    assert_eq!(t.log, [(Nav::Next, 1)]);
}

#[test]
fn the_steps_follow_the_ring() {
    // a pixel at the ring's inner edge: atan(2^-(n-1)) <= 1/r
    assert_eq!(steps(32), 6);
    assert_eq!(steps(64), 7);
    assert_eq!(steps(65), 8);
    assert_eq!(steps(100), 8);
    assert_eq!(steps(128), 8);
    assert_eq!(steps(30000), 10);
}

#[test]
fn a_mirror_turns_clockwise_into_prev() {
    // the touch driver's mirror: clockwise on the glass, x mirrored, is
    // anticlockwise in display coordinates
    let mut t = T::new();
    for i in 0..=30 {
        let a = (i as f64 * 3.0).to_radians();
        t.s(true, 239 - (120.0 + 100.0 * a.cos()).round() as i16, (120.0 + 100.0 * a.sin()).round() as i16);
    }
    t.release();
    assert_eq!(t.net(), -6);
}

/// 240 x 280: the centre at (120, 140); the ring reaches the top and the
/// bottom edges
struct Tall;
impl Geometry for Tall {
    const CX: i16 = 120;
    const CY: i16 = 140;
}

#[test]
fn a_rectangle_turns_as_a_circle() {
    let mut t = T::<Tall>::on();
    // around the corners: the radius from 100 to 170
    t.arc(0.0, 360.0, |a| 100.0 + 70.0 * (2.0 * a.to_radians()).sin().abs()).release();
    assert_eq!(t.net(), 24);
    let mut t = T::<Tall>::on();
    line(&mut t, 20.0, 140.0, 200.0, 140.0);
    t.release();
    assert_eq!(t.log, [(Nav::Back, 1)]);
}

/// a touch panel turned a quarter clockwise against the display
struct Turned;
impl Geometry for Turned {
    const CX: i16 = 120;
    const CY: i16 = 120;
    const ORIENTATION: u8 = 1;
}

#[test]
fn the_orientation_turns_the_back_swipe() {
    // a quarter turn: the touch's 12 o'clock is the display's 3 o'clock;
    // left to right on the display is bottom to top on the touch
    let mut t = T::<Turned>::on();
    line(&mut t, 120.0, 220.0, 120.0, 40.0);
    t.release();
    assert_eq!(t.log, [(Nav::Back, 1)]);
    let mut t = T::<Turned>::on();
    line(&mut t, 20.0, 120.0, 200.0, 120.0);
    t.release();
    assert!(t.log.is_empty());
    // the wheel the same
    let mut t = T::<Turned>::on();
    t.arc(0.0, 360.0, |_| 100.0).release();
    assert_eq!(t.net(), 24);
}

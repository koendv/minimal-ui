// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The trace tests of touch_nav.c (test_touch_nav.c), ported: scripted
//! touches sampled every 10 ms (or 30 ms), the events and their timing.
//! Changed: the long press gives nothing (touch_nav.c: BACK); t15, t18 and
//! t23 start their drags at x 30, out of the band of the back swipe. New:
//! the back swipe, from the left edge.

use touch_nav::{Config, Nav, TouchNav};

const C: Config = Config::DEFAULT;

struct T {
    nav: TouchNav,
    now: u16,
    tick: u16,
    x: i16,
    y: i16,
    down: bool,
    log: Vec<(Nav, u8, u16)>,
}

impl T {
    fn begin(t_start: u16) -> T {
        T { nav: TouchNav::new(C), now: t_start, tick: 10, x: 0, y: 0, down: false, log: vec![] }
    }
    fn at(t_start: u16, tick: u16) -> T {
        let mut t = T::begin(t_start);
        t.tick = tick;
        t
    }
    fn step(&mut self) {
        self.now = self.now.wrapping_add(self.tick);
        if let Some((ev, n)) = self.nav.update(self.down, self.x, self.y, self.now) {
            self.log.push((ev, n, self.now));
        }
    }
    fn press(&mut self, x: i16, y: i16) -> &mut Self {
        (self.x, self.y, self.down) = (x, y, true);
        self.step();
        self
    }
    fn mv(&mut self, x: i16, y: i16) -> &mut Self {
        (self.x, self.y) = (x, y);
        self.step();
        self
    }
    fn hold(&mut self, ms: u16) -> &mut Self {
        let mut i = 0;
        while i < ms {
            self.step();
            i += self.tick;
        }
        self
    }
    fn release(&mut self) -> &mut Self {
        self.down = false;
        self.step();
        self
    }
    fn count(&self, ev: Nav) -> usize {
        self.log.iter().filter(|e| e.0 == ev).count()
    }
    fn times(&self, ev: Nav) -> Vec<u16> {
        self.log.iter().filter(|e| e.0 == ev).map(|e| e.2).collect()
    }
    fn gap(&self, ev: Nav, i: usize) -> Option<u16> {
        let t = self.times(ev);
        (i + 1 < t.len()).then(|| t[i + 1].wrapping_sub(t[i]))
    }
    fn min_gap(&self, ev: Nav) -> u16 {
        let t = self.times(ev);
        t.windows(2).map(|w| w[1].wrapping_sub(w[0])).min().unwrap_or(u16::MAX)
    }
    fn first_index_with_step(&self, n: u8) -> Option<usize> {
        self.log.iter().position(|e| e.1 == n)
    }
    fn max_step(&self) -> u8 {
        self.log.iter().map(|e| e.1).max().unwrap_or(0)
    }
    fn n(&self) -> usize {
        self.log.len()
    }
}

#[test]
fn t01_tap() {
    let mut t = T::begin(0);
    t.press(100, 100).hold(100).release();
    assert!(t.n() == 1 && t.count(Nav::Select) == 1);
}

#[test]
fn t02_tap_with_jitter() {
    let mut t = T::begin(0);
    t.press(100, 100).mv(112, 88).mv(85, 115).mv(100, 100).release();
    assert!(t.n() == 1 && t.count(Nav::Select) == 1);
}

#[test]
fn t03_long_press_gives_nothing() {
    // touch_nav.c: BACK once; here the long press is unused
    let mut t = T::begin(0);
    t.press(100, 100).hold(800).release();
    assert_eq!(t.n(), 0);
}

#[test]
fn t04_slow_drag_right() {
    let mut t = T::begin(0);
    t.press(100, 100).mv(120, 100).hold(1000).release();
    assert!(t.count(Nav::Inc) == 3 && t.n() == 3);
    assert!(t.gap(Nav::Inc, 0) == Some(400) && t.gap(Nav::Inc, 1) == Some(400));
    assert_eq!(t.max_step(), 1);
}

#[test]
fn t05_slow_drag_right_timer_wrap() {
    let mut t = T::begin(65400);
    t.press(100, 100).mv(120, 100).hold(1000).release();
    assert!(t.count(Nav::Inc) == 3 && t.n() == 3);
}

#[test]
fn t06_flick() {
    let mut t = T::begin(0);
    t.press(100, 100).mv(120, 100).mv(150, 100).mv(180, 100).release();
    assert!(t.n() == 1 && t.count(Nav::Inc) == 1);
}

#[test]
fn t07_four_directions() {
    let mut t = T::begin(0);
    t.press(100, 100).mv(100, 125).hold(50).release();
    assert!(t.n() == 1 && t.count(Nav::Next) == 1);
    let mut t = T::begin(0);
    t.press(100, 100).mv(100, 75).hold(50).release();
    assert!(t.n() == 1 && t.count(Nav::Prev) == 1);
    let mut t = T::begin(0);
    t.press(100, 100).mv(75, 100).hold(50).release();
    assert!(t.n() == 1 && t.count(Nav::Dec) == 1);
}

#[test]
fn t08_diagonal_close_then_horizontal() {
    let mut t = T::begin(0);
    t.press(100, 100).mv(118, 114);
    assert_eq!(t.n(), 0);
    t.mv(140, 108);
    assert!(t.n() == 1 && t.count(Nav::Inc) == 1);
    t.release();
    assert_eq!(t.count(Nav::Select), 0);
}

#[test]
fn t09_diagonal_far() {
    let mut t = T::begin(0);
    t.press(100, 100).mv(135, 130).release();
    assert!(t.n() == 1 && t.count(Nav::Inc) == 1);
}

#[test]
fn t10_axis_lock() {
    let mut t = T::begin(0);
    t.press(100, 100).mv(120, 100).mv(120, 200).hold(50).release();
    assert!(t.count(Nav::Inc) == 1 && t.count(Nav::Next) == 0);
}

#[test]
fn t11_centre_stops_crossing_reverses() {
    let mut t = T::begin(0);
    t.press(100, 100).mv(120, 100);
    t.mv(103, 100).hold(500);
    assert_eq!(t.n(), 1);
    t.mv(80, 100);
    assert!(t.count(Nav::Inc) == 1 && t.count(Nav::Dec) == 1);
}

#[test]
fn t12_direct_reversal() {
    let mut t = T::begin(0);
    t.press(100, 100).mv(120, 100).mv(80, 100).hold(10).release();
    assert!(t.count(Nav::Inc) == 1 && t.count(Nav::Dec) == 1);
}

#[test]
fn t13_menu_cap() {
    let mut t = T::begin(0);
    t.press(100, 20).mv(100, 220).hold(2000).release();
    assert!(t.count(Nav::Next) > 5);
    assert!(t.gap(Nav::Next, 0).unwrap() >= C.first_ms);
    assert!(t.min_gap(Nav::Next) >= C.menu_min_ms);
    assert_eq!(t.max_step(), 1);
}

#[test]
fn t14_speed_change_takes_effect_immediately() {
    let mut t = T::begin(0);
    t.press(100, 100).mv(120, 100).hold(100).mv(180, 100).hold(400).release();
    assert_eq!(t.gap(Nav::Inc, 0), Some(C.first_ms)); // not 400
}

#[test]
fn t15_outer_band_escalation_and_brake() {
    let mut t = T::begin(0);
    t.press(30, 100).mv(210, 100).hold(4000);
    assert!(t.gap(Nav::Inc, 0).unwrap() >= C.first_ms);
    assert_eq!(t.min_gap(Nav::Inc), 100); // 10 steps/s, never faster
    assert_eq!(t.first_index_with_step(C.step_mid), Some(C.mid_after as usize));
    assert_eq!(t.first_index_with_step(C.step_big), Some(C.big_after as usize));
    assert_eq!(t.log.last().unwrap().1, C.step_big);
    let before = t.n();
    t.mv(40, 100).hold(1000); // d = 20 px: band 0
    assert!(t.n() - before >= 2 && t.n() - before <= 3);
    assert_eq!(t.log.last().unwrap().1, 1);
    let k = t.n();
    assert_eq!(t.log[k - 1].2.wrapping_sub(t.log[k - 2].2), 400);
    t.release();
}

#[test]
fn t16_reset_mid_press() {
    let mut t = T::begin(0);
    t.press(100, 100);
    t.nav.reset();
    t.release();
    assert_eq!(t.n(), 0);
}

#[test]
fn t17_no_select_after_drag() {
    let mut t = T::begin(0);
    t.press(100, 100).mv(100, 130).mv(100, 100).release();
    assert_eq!(t.count(Nav::Select), 0);
}

#[test]
fn t18_rate_never_above_10_per_s() {
    let mut t = T::begin(0);
    t.press(30, 100);
    let mut x = 40;
    while x <= 230 {
        t.mv(x, 100).hold(300);
        x += 10;
    }
    t.release();
    assert!(t.min_gap(Nav::Inc) >= 100);
}

#[test]
fn t19_30ms_tap() {
    let mut t = T::at(0, 30);
    t.press(100, 100).hold(90).release();
    assert!(t.n() == 1 && t.count(Nav::Select) == 1);
}

#[test]
fn t20_30ms_long_press_gives_nothing() {
    let mut t = T::at(0, 30);
    t.press(100, 100).hold(800).release();
    assert_eq!(t.n(), 0);
}

#[test]
fn t21_30ms_slow_drag() {
    let mut t = T::at(0, 30);
    t.press(100, 100).mv(120, 100).hold(1000).release();
    assert_eq!(t.count(Nav::Inc), 3);
    let g = t.gap(Nav::Inc, 0).unwrap();
    assert!((400..430).contains(&g)); // quantised to the sample period
}

#[test]
fn t22_30ms_flick() {
    let mut t = T::at(0, 30);
    t.press(100, 100).mv(130, 100).mv(170, 100).release();
    assert!(t.n() == 1 && t.count(Nav::Inc) == 1);
}

#[test]
fn t23_30ms_outer_band() {
    let mut t = T::at(0, 30);
    t.press(30, 100).mv(210, 100).hold(4000).release();
    let g = t.min_gap(Nav::Inc);
    assert!((100..=120).contains(&g));
    assert_eq!(t.first_index_with_step(C.step_mid), Some(C.mid_after as usize));
}

#[test]
fn t24_30ms_menu_cap() {
    let mut t = T::at(0, 30);
    t.press(100, 20).mv(100, 220).hold(2000).release();
    assert!(t.min_gap(Nav::Next) >= C.menu_min_ms);
    assert_eq!(t.max_step(), 1);
}

/* the back swipe: from the left band (x < 2 * 14 = 28), at least 96 px to
 * the right, more sideways than vertical. Swipes measured on the board,
 * from the right edge (the first design), mirrored (x to 240 - x); and one
 * measured from the left edge */

/// a swipe sampled every 30 ms, the finger moving in steps
fn swipe(from: (i16, i16), to: (i16, i16), steps: i16) -> T {
    let mut t = T::at(0, 30);
    t.press(from.0, from.1);
    for k in 1..=steps {
        t.mv(from.0 + (to.0 - from.0) * k / steps, from.1 + (to.1 - from.1) * k / steps);
    }
    t.release();
    t
}

/// a swipe measured from the right edge, mirrored
fn mirrored(from: (i16, i16), to: (i16, i16), steps: i16) -> T {
    swipe((240 - from.0, from.1), (240 - to.0, to.1), steps)
}

#[test]
fn b1_back_swipe_level() {
    // measured: (232, 198) to (16, 196) in 330 ms
    let t = mirrored((232, 198), (16, 196), 10);
    assert_eq!(t.log.iter().map(|e| e.0).collect::<Vec<_>>(), vec![Nav::Back]);
}

#[test]
fn b2_back_swipe_rising() {
    // measured: (229, 182) to (16, 122), and the first run (228, 258) to
    // (16, 164): more sideways than vertical
    assert_eq!(mirrored((229, 182), (16, 122), 18).log.iter().map(|e| e.0).collect::<Vec<_>>(), vec![Nav::Back]);
    assert_eq!(mirrored((228, 258), (16, 164), 45).log.iter().map(|e| e.0).collect::<Vec<_>>(), vec![Nav::Back]);
}

#[test]
fn b3_natural_swipes_lifting_early_give_back() {
    // measured: the finger lifts a third of the way across
    for (from, to) in [((232, 237), (104, 187)), ((219, 202), (35, 165)), ((229, 258), (65, 179)), ((233, 225), (60, 149))] {
        assert_eq!(mirrored(from, to, 6).log.iter().map(|e| e.0).collect::<Vec<_>>(), vec![Nav::Back], "{from:?} {to:?}");
    }
}

#[test]
fn b3b_a_short_move_from_the_left_edge_gives_nothing() {
    assert_eq!(swipe((10, 150), (70, 150), 4).n(), 0);
}

#[test]
fn b4_steep_swipe_from_the_left_edge_gives_nothing() {
    assert_eq!(swipe((10, 40), (220, 260), 10).n(), 0);
}

#[test]
fn b5_drag_from_the_left_band_gives_no_steps() {
    // an Inc drag that starts just inside the band: reserved for the swipe
    let mut t = T::at(0, 30);
    t.press(25, 100).mv(60, 100).hold(1000).release();
    assert_eq!(t.n(), 0);
}

#[test]
fn b6_drag_just_right_of_the_band_steps() {
    let mut t = T::at(0, 30);
    t.press(35, 100).mv(60, 100).hold(100).release();
    assert!(t.count(Nav::Inc) >= 1 && t.count(Nav::Back) == 0);
}

#[test]
fn b7_tap_in_the_left_band_is_a_tap() {
    let mut t = T::at(0, 30);
    t.press(15, 150).hold(90).release();
    assert!(t.n() == 1 && t.count(Nav::Select) == 1);
}

#[test]
fn b8_swipe_from_the_left_edge_measured_gives_back() {
    // measured: (14, 101) to (230, 204)
    let t = swipe((14, 101), (230, 204), 25);
    assert_eq!(t.log.iter().map(|e| e.0).collect::<Vec<_>>(), vec![Nav::Back]);
}

#[test]
fn b9_swipe_from_the_right_edge_gives_nothing() {
    // measured: (232, 198) to (16, 196): back before, a Dec drag now
    assert_eq!(swipe((232, 198), (16, 196), 10).count(Nav::Back), 0);
}

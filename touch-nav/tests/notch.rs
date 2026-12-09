// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The position mode (repeat: false): a step per notch crossed, back the
//! other way a step back, nothing while still, hysteresis at a notch.
//! Notches: the edge of the dead zone (15 px), then 24, 16, 16, 12 ...
//! horizontally (16, 40, 56, 72, 84, 96 ...) and 32 vertically (16, 48,
//! 80, 112 ...).

use touch_nav::{Config, Nav, TouchNav};

const C: Config = Config { repeat: false, ..Config::DEFAULT };

/// samples every 30 ms; the events, with their counts
struct T {
    nav: TouchNav,
    now: u16,
    log: Vec<(Nav, u8)>,
}

impl T {
    fn new() -> T {
        T { nav: TouchNav::new(C), now: 0, log: vec![] }
    }
    fn s(&mut self, down: bool, x: i16, y: i16) -> &mut Self {
        self.now = self.now.wrapping_add(30);
        if let Some(e) = self.nav.update(down, x, y, self.now) {
            self.log.push(e);
        }
        self
    }
    fn press(&mut self, x: i16, y: i16) -> &mut Self {
        self.s(true, x, y)
    }
    fn mv(&mut self, x: i16, y: i16) -> &mut Self {
        self.s(true, x, y)
    }
    fn release(&mut self) -> &mut Self {
        self.s(false, 0, 0)
    }
    /// the steps along an axis: Inc/Next positive, Dec/Prev negative
    fn net(&self) -> i32 {
        self.log
            .iter()
            .map(|&(e, n)| match e {
                Nav::Inc | Nav::Next => n as i32,
                Nav::Dec | Nav::Prev => -(n as i32),
                _ => 0,
            })
            .sum()
    }
}

#[test]
fn a_drag_across_k_notches_gives_k_steps() {
    // right: notches at 16, 40, 56, 72: to x + 75, four
    let mut t = T::new();
    t.press(100, 150);
    for x in (101..=175).step_by(3) {
        t.mv(x, 150);
    }
    assert_eq!(t.net(), 4);
    assert!(t.log.iter().all(|e| e.0 == Nav::Inc));
    // down: notches at 16, 48, 80, 112: to y + 100, three
    let mut t = T::new();
    t.press(120, 50);
    for y in (51..=150).step_by(4) {
        t.mv(120, y);
    }
    assert_eq!(t.net(), 3);
    assert!(t.log.iter().all(|e| e.0 == Nav::Next));
}

#[test]
fn the_first_step_on_leaving_the_dead_zone() {
    let mut t = T::new();
    t.press(100, 150).mv(110, 150).mv(115, 150);
    assert_eq!(t.log.len(), 0);
    t.mv(116, 150);
    assert_eq!(t.log, vec![(Nav::Inc, 1)]);
}

#[test]
fn back_to_the_start_gives_the_steps_back() {
    let mut t = T::new();
    t.press(100, 150);
    for x in (101..=175).step_by(3) {
        t.mv(x, 150);
    }
    for x in (100..=175).rev().step_by(3) {
        t.mv(x, 150);
    }
    t.mv(100, 150);
    assert_eq!(t.net(), 0);
    assert_eq!(t.log.iter().filter(|e| e.0 == Nav::Dec).map(|e| e.1 as i32).sum::<i32>(), 4);
}

#[test]
fn holding_still_gives_nothing() {
    let mut t = T::new();
    t.press(100, 150).mv(145, 150); // three notches: 16, 40, (56 not yet)
    let n = t.log.len();
    for _ in 0..100 {
        t.mv(145, 150);
    }
    assert_eq!(t.log.len(), n);
}

#[test]
fn a_finger_wobbling_on_a_notch_does_not_flicker() {
    // on the notch at 40: 140 crosses it; back to 137 (within 4) nothing
    let mut t = T::new();
    t.press(100, 150).mv(130, 150).mv(140, 150);
    let net = t.net();
    for _ in 0..20 {
        t.mv(137, 150).mv(141, 150);
    }
    assert_eq!(t.net(), net);
    // past the hysteresis: a step back
    t.mv(135, 150);
    assert_eq!(t.net(), net - 1);
}

#[test]
fn two_notches_in_one_sample_give_one_event_of_two() {
    let mut t = T::new();
    t.press(100, 150).mv(116, 150); // the first
    t.mv(158, 150); // 40 and 56 at once
    assert_eq!(t.log, vec![(Nav::Inc, 1), (Nav::Inc, 2)]);
}

#[test]
fn reversing_past_the_start_steps_the_other_way() {
    let mut t = T::new();
    t.press(100, 150).mv(130, 150); // +1
    t.mv(60, 150); // through the start to -40: -1 back, then 16, 40: -2
    assert_eq!(t.net(), -2);
}

#[test]
fn the_axis_stays_locked_tap_and_back_swipe_unchanged() {
    let mut t = T::new();
    t.press(100, 150).mv(130, 150).mv(130, 250);
    assert!(t.log.iter().all(|e| e.0 == Nav::Inc));
    let mut t = T::new();
    t.press(100, 150).mv(103, 152).release();
    assert_eq!(t.log, vec![(Nav::Select, 1)]);
    let mut t = T::new();
    t.press(8, 198);
    for x in (10..=140).step_by(20) {
        t.mv(x, 195);
    }
    t.release();
    assert_eq!(t.log, vec![(Nav::Back, 1)]);
}

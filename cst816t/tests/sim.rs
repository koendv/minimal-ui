// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The tests of cst816.c (test_cst816.c), ported: a simulated chip behind
//! a mock I2C bus; the register writes of init(), the status decoding, no
//! I2C traffic while idle, an I2C error never a release. The samples drive
//! touch-nav, as there.

use cst816t::{Chip, Config, Cst816t, Error, reg};
use embedded_hal::i2c::{ErrorKind, ErrorType, I2c, Operation};
use std::cell::RefCell;
use std::rc::Rc;
use touch_nav::{Nav, TouchNav};

#[derive(Default)]
struct State {
    regs: Vec<u8>,
    writes: Vec<u32>,
    reads: u32,
    fail: bool,
}

#[derive(Clone)]
struct Sim(Rc<RefCell<State>>);

#[derive(Debug)]
struct E;
impl embedded_hal::i2c::Error for E {
    fn kind(&self) -> ErrorKind {
        ErrorKind::Other
    }
}
impl ErrorType for Sim {
    type Error = E;
}
impl I2c for Sim {
    fn transaction(&mut self, addr: u8, ops: &mut [Operation<'_>]) -> Result<(), E> {
        assert_eq!(addr, cst816t::ADDRESS);
        let mut s = self.0.borrow_mut();
        if s.fail {
            return Err(E);
        }
        let mut at = 0usize;
        for op in ops {
            match op {
                Operation::Write(b) if b.len() == 1 => at = b[0] as usize,
                Operation::Write(b) => {
                    s.regs[b[0] as usize] = b[1];
                    s.writes[b[0] as usize] += 1;
                }
                Operation::Read(buf) => {
                    s.reads += 1;
                    buf.copy_from_slice(&s.regs[at..at + buf.len()]);
                }
            }
        }
        Ok(())
    }
}

/// a fresh chip with the datasheet defaults, and its driver
fn sim(chip_id: u8, cfg: Config) -> (Sim, Cst816t<Sim>) {
    let mut st = State { regs: vec![0; 256], writes: vec![0; 256], ..Default::default() };
    st.regs[reg::AUTO_RESET as usize] = 5;
    st.regs[reg::LONG_RESET as usize] = 10;
    st.regs[reg::CHIP_ID as usize] = chip_id;
    let s = Sim(Rc::new(RefCell::new(st)));
    let d = Cst816t::new(s.clone(), cfg);
    (s, d)
}

/// the touch data registers as the chip sets them; status 0x00, 0x80, 0x40
fn touch(s: &Sim, status: u8, fingers: u8, x: u16, y: u16) {
    let mut st = s.0.borrow_mut();
    st.regs[0x01] = 0x05; // a stale gesture code: ignored
    st.regs[0x02] = fingers;
    st.regs[0x03] = status | ((x >> 8) & 0x0F) as u8;
    st.regs[0x04] = x as u8;
    st.regs[0x05] = ((y >> 8) & 0x0F) as u8;
    st.regs[0x06] = y as u8;
}

/// the driver's samples into touch-nav, as the board does
struct Run {
    nav: TouchNav,
    t: u16,
    events: Vec<Nav>,
}
impl Run {
    fn new() -> Run {
        Run::with(touch_nav::Config::DEFAULT)
    }
    fn with(cfg: touch_nav::Config) -> Run {
        Run { nav: TouchNav::new(cfg), t: 0, events: vec![] }
    }
    fn task(&mut self, d: &mut Cst816t<Sim>, irq: bool) {
        self.t = self.t.wrapping_add(10);
        if let Some(s) = d.task(irq)
            && let Some((ev, _)) = self.nav.update(s.down, s.x, s.y, self.t)
        {
            self.events.push(ev);
        }
    }
    fn count(&self, ev: Nav) -> usize {
        self.events.iter().filter(|e| **e == ev).count()
    }
}

#[test]
fn init_cst816t() {
    for keep_awake in [true, false] {
        let (s, mut d) = sim(0xB5, Config { keep_awake, ..Config::DEFAULT });
        assert_eq!(d.init().unwrap(), Chip::Cst816T);
        let st = s.0.borrow();
        assert_eq!(st.regs[reg::IRQ_CTL as usize], 0x60);
        assert_eq!(st.regs[reg::MOTION as usize], 0);
        assert!(st.regs[reg::AUTO_RESET as usize] == 0 && st.writes[reg::AUTO_RESET as usize] == 1);
        assert!(st.regs[reg::LONG_RESET as usize] == 0 && st.writes[reg::LONG_RESET as usize] == 1);
        assert_eq!(st.regs[reg::SCAN_PERIOD as usize], 3);
        assert_eq!(st.writes[reg::IO_CTL as usize], 0); // never written
        assert_eq!(st.writes[reg::SLEEP_MODE as usize], 0);
        if keep_awake {
            assert_ne!(st.regs[reg::NO_SLEEP as usize], 0);
        } else {
            assert_eq!(st.writes[reg::NO_SLEEP as usize], 0);
        }
    }
}

#[test]
fn init_cst716_leaves_the_undocumented_registers_alone() {
    let (s, mut d) = sim(0x20, Config::DEFAULT);
    assert_eq!(d.init().unwrap(), Chip::Cst716);
    let st = s.0.borrow();
    for r in [reg::AUTO_RESET, reg::LONG_RESET, reg::NO_SLEEP, reg::SCAN_PERIOD] {
        assert_eq!(st.writes[r as usize], 0);
    }
}

#[test]
fn init_no_chip_or_blank_chip() {
    let (_, mut d) = sim(0, Config::DEFAULT);
    assert!(matches!(d.init(), Err(Error::NoChip)));
    let (s, mut d) = sim(0xB5, Config::DEFAULT);
    s.0.borrow_mut().fail = true;
    assert!(matches!(d.init(), Err(Error::NoChip)));
}

#[test]
fn idle_no_int_no_i2c_traffic() {
    let (s, mut d) = sim(0xB5, Config::DEFAULT);
    let mut r = Run::new();
    for _ in 0..100 {
        r.task(&mut d, false);
    }
    assert_eq!(s.0.borrow().reads, 0);
}

#[test]
fn tap_first_contact_lift_gives_one_select() {
    let (s, mut d) = sim(0xB5, Config::DEFAULT);
    let mut r = Run::new();
    touch(&s, 0x00, 1, 120, 120);
    r.task(&mut d, true);
    touch(&s, 0x80, 1, 121, 120);
    r.task(&mut d, true);
    touch(&s, 0x80, 1, 121, 121);
    r.task(&mut d, true);
    touch(&s, 0x40, 1, 121, 121);
    r.task(&mut d, true);
    assert_eq!(r.count(Nav::Select), 1);
    let reads = s.0.borrow().reads;
    for _ in 0..10 {
        r.task(&mut d, false); // idle again
    }
    assert_eq!(s.0.borrow().reads, reads);
}

#[test]
fn a_finger_count_of_0_also_releases() {
    let (s, mut d) = sim(0xB5, Config::DEFAULT);
    let mut r = Run::new();
    touch(&s, 0x00, 1, 50, 50);
    r.task(&mut d, true);
    touch(&s, 0x80, 0, 50, 50);
    r.task(&mut d, true);
    assert_eq!(r.count(Nav::Select), 1);
}

#[test]
fn reads_while_touched_even_without_int() {
    let (s, mut d) = sim(0xB5, Config::DEFAULT);
    let mut r = Run::new();
    touch(&s, 0x00, 1, 100, 100);
    r.task(&mut d, true);
    {
        let mut st = s.0.borrow_mut();
        st.regs[0x03] = 0x80;
        st.regs[0x04] = 130; // the finger moved right, no INT
    }
    let reads = s.0.borrow().reads;
    r.task(&mut d, false);
    assert_eq!(s.0.borrow().reads, reads + 1);
    assert_eq!(r.count(Nav::Inc), 1);
    touch(&s, 0x40, 1, 130, 100);
    r.task(&mut d, true);
}

#[test]
fn an_i2c_error_during_a_press_is_skipped_not_a_release() {
    let (s, mut d) = sim(0xB5, Config::DEFAULT);
    let mut r = Run::new();
    touch(&s, 0x00, 1, 100, 100);
    r.task(&mut d, true);
    s.0.borrow_mut().fail = true;
    r.task(&mut d, false);
    r.task(&mut d, false);
    assert_eq!(r.count(Nav::Select), 0);
    s.0.borrow_mut().fail = false;
    touch(&s, 0x80, 1, 100, 100);
    r.task(&mut d, true);
    touch(&s, 0x40, 1, 100, 100);
    r.task(&mut d, true);
    assert_eq!(r.count(Nav::Select), 1);
}

#[test]
fn twelve_bit_coordinates_decoded() {
    let (s, mut d) = sim(0xB5, Config::DEFAULT);
    // x 0x123 needs bit 8: beyond a 240-wide panel, in touch-nav's back
    // band; this test is the chip's decoding, so a panel 4096 wide
    let mut r = Run::with(touch_nav::Config { width: 4096, height: 4096, ..touch_nav::Config::DEFAULT });
    touch(&s, 0x00, 1, 0x123, 0x0AB);
    r.task(&mut d, true);
    touch(&s, 0x80, 1, 0x123 + 40, 0x0AB);
    r.task(&mut d, true);
    assert_eq!(r.count(Nav::Inc), 1); // dx = 40 through bits 11:8
    touch(&s, 0x40, 1, 0x123 + 40, 0x0AB);
    r.task(&mut d, true);
}

#[test]
fn orientation_swap_and_mirror() {
    let (s, mut d) = sim(0xB5, Config { swap_xy: true, mirror_x: true, ..Config::DEFAULT });
    touch(&s, 0x00, 1, 10, 20);
    let smp = d.task(true).unwrap();
    // swapped: (20, 10); mirrored in x on a 240-wide display: 219
    assert_eq!((smp.down, smp.x, smp.y), (true, 219, 10));
}

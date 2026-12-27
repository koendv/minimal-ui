// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! A bus that fails during an update: a command lost (a window command
//! perhaps, the pixels after it in the wrong place), pixels lost, or the
//! flush failed. update() returns the error; the next update sends the
//! whole screen, and the screen is the same as that of a menu that never
//! failed. The demo menu, a bitmap of one tile row.

#![allow(dead_code)]

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_24.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len};
use minimal_ui::sim::{model, Dc, Model, NoDelay, Spi};
use minimal_ui::{Action, App, Bus, Display, Edit, Event, Font, Form, Item, Memory, Menu, Panel, Rgb444, SpiBus, Ui, Width};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

include!("../demo/forms.rs");

/// the demo's screen, 240 x 240 (demo/forms.rs)
const DEMO_HEIGHT: u16 = 240;

fn demo() -> Demo {
    Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram: MUI_2BPP_VRAM }
}

/// what fails: the n-th command or send from now on, lost; or the flush
#[derive(Clone, Copy, PartialEq, Debug)]
enum Plan {
    Nothing,
    Command(u32),
    Send(u32),
    Flush,
}

/// The simulator's bus, failing once as planned.
struct Fail {
    bus: SpiBus<'static, Spi, Dc>,
    plan: Rc<Cell<Plan>>,
}

impl Bus for Fail {
    type Error = &'static str;

    fn command(&mut self, cmd: u8, args: &[u8]) -> Result<(), &'static str> {
        if let Plan::Command(n) = self.plan.get() {
            if n == 0 {
                self.plan.set(Plan::Nothing);
                return Err("a command lost");
            }
            self.plan.set(Plan::Command(n - 1));
        }
        self.bus.command(cmd, args).map_err(|_| "the SPI")
    }

    fn buffer(&mut self) -> &mut [u8] {
        self.bus.buffer()
    }

    fn send(&mut self, n: usize) -> Result<(), &'static str> {
        if let Plan::Send(k) = self.plan.get() {
            if k == 0 {
                self.plan.set(Plan::Nothing);
                return Err("pixels lost");
            }
            self.plan.set(Plan::Send(k - 1));
        }
        self.bus.send(n).map_err(|_| "the SPI")
    }

    fn flush(&mut self) -> Result<(), &'static str> {
        self.bus.flush().map_err(|_| "the SPI")?;
        if self.plan.get() == Plan::Flush {
            self.plan.set(Plan::Nothing);
            return Err("the flush failed");
        }
        Ok(())
    }
}

/// the menu, its model, the y offset of the screen, the plan
type Setup = (Menu<'static, Demo, Fail>, Rc<RefCell<Model>>, usize, Rc<Cell<Plan>>);

/// The demo menu on a failing bus, drawn whole.
fn menu(state: &mut Demo) -> Setup {
    let (m, spi, dc) = model();
    let tx: &'static mut [u8] = Box::leak(vec![0u8; tx_len::<Rgb444>(240)].into_boxed_slice());
    let plan = Rc::new(Cell::new(Plan::Nothing));
    let mut display = Display::new(Fail { bus: SpiBus::new(spi, dc, tx), plan: plan.clone() }, Panel::P240X280, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let y_off = display.panel.y_offset as usize;
    let mem = Memory {
        bitmap: Box::leak(vec![0u8; buffer_len(240, 1)].into_boxed_slice()),
        map: Box::leak(vec![0u8; map_len(240, 1)].into_boxed_slice()),
    };
    let mut menu: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, mem, &UI_EN);
    menu.update(Event::Refresh, state).unwrap();
    m.borrow_mut().take_rows();
    (menu, m, y_off, plan)
}

/// A focus move fails as planned; then the next focus move. The screen
/// against that of a menu that never failed. False: the plan reached past
/// the update, nothing failed.
fn fails(what: Plan) -> bool {
    let (mut s, mut t) = (demo(), demo());
    let (mut failing, f, y_off, plan) = menu(&mut s);
    let (mut fine, g, _, _) = menu(&mut t);
    plan.set(what);
    let r = failing.update(Event::Next, &mut s);
    if plan.get() != Plan::Nothing {
        assert!(r.is_ok(), "{what:?}: an error, nothing failed");
        return false;
    }
    assert!(r.is_err(), "{what:?}: no error");
    fine.update(Event::Next, &mut t).unwrap();
    f.borrow_mut().take_rows();
    failing.update(Event::Next, &mut s).unwrap();
    fine.update(Event::Next, &mut t).unwrap();
    assert_eq!(f.borrow_mut().take_rows().map(|(a, b)| ((a - y_off) / 8, (b - y_off) / 8)), Some((0, 29)), "{what:?}: the whole screen sent");
    assert!(f.borrow().screen(0, y_off, 240, 240) == g.borrow().screen(0, y_off, 240, 240), "{what:?}: the screen differs");
    true
}

#[test]
fn a_command_lost() {
    let mut n = 0;
    while fails(Plan::Command(n)) {
        n += 1;
    }
    assert!(n >= 3, "a focus move of {n} commands");
}

#[test]
fn pixels_lost() {
    let mut n = 0;
    while fails(Plan::Send(n)) {
        n += 1;
    }
    assert!(n >= 8, "a focus move of {n} sends");
}

#[test]
fn the_flush_failed() {
    assert!(fails(Plan::Flush));
}

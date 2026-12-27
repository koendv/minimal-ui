// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The frames of the GIF of the demo menu, on the PY32F030's whole panel,
//! 240 x 280, on the simulator of the ST7789, as the board draws them: a
//! walk through the forms in English, the switch to Chinese (the menu
//! starts again in it, as the board), the same walk, and back. Each frame a
//! PNM, NNN-MS.pnm: its number and how long it shows.
//!
//!     cargo run --release -- DIR
#![allow(dead_code)]
use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len};
use minimal_ui::sim::{model, NoDelay};
use minimal_ui::{Action, App, Display, Edit, Event, Font, Form, Item, Memory, Menu, Panel, Print, Rgb444, SpiBus, Ui, Width};

mod fonts {
    include!(concat!(env!("OUT_DIR"), "/fonts.rs"));
    pub use ICON_FONT as ICONS_24;
}
const DEMO_HEIGHT: u16 = 280;
include!("../../../minimal-ui-demo/demo/forms.rs");

use Event::{Down as D, Next as N, Prev as P, Select as S, Up as U};

/// one walk: settings, serial, about, back to the main menu
const WALK: &[(Event, u32)] = &[
    (S, 900),                                     // SETTINGS, the focus on Language
    (N, 500), (S, 700), (S, 700),                 // Backlight off, on
    (N, 500), (U, 400), (U, 400), (D, 400), (D, 700), // Brightness up twice, down twice
    (N, 500), (S, 700), (S, 700),                 // Sleep on, off
    (N, 500), (S, 900),                           // Back: the main menu
    (N, 500), (S, 900),                           // SERIAL
    (U, 500), (U, 500), (D, 500), (D, 700),       // the baud rate up and down
    (N, 500), (N, 500), (S, 700),                 // 2 stop bits
    (P, 500), (S, 700),                           // 1 stop bit
    (N, 500), (N, 500), (S, 900),                 // Back
    (N, 500), (S, 1500),                          // ABOUT
    (S, 900),                                     // Back
];

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "frames".into());
    std::fs::create_dir_all(&dir).unwrap();
    let (_m, spi, dc) = model();
    let tx: &'static mut [u8] = Box::leak(vec![0u8; tx_len::<Rgb444>(SCREEN.width_px)].into_boxed_slice());
    let mut display = Display::new(SpiBus::new(spi, dc, tx), Panel::P240X280, Rgb444);
    display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
    display.on(&mut NoDelay).unwrap();
    let mem = Memory {
        bitmap: Box::leak(vec![0u8; buffer_len(SCREEN.width_px, SCREEN.tile_rows())].into_boxed_slice()),
        map: Box::leak(vec![0u8; map_len(SCREEN.width_px, SCREEN.tile_rows())].into_boxed_slice()),
    };
    // the PY32F030's display memory, as its About form shows it
    let mut state = Demo { language: 0, backlight: true, sleep: false, brightness: 8, speed: 1, stop_bits: 0, status: [5, 3, 3, 1, 0], vram: 1215 };
    let mut menu: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, mem, &UI_EN);
    menu.update(Event::Refresh, &mut state).unwrap();
    // English: the walk, then Language to Chinese; Chinese: the walk, then back
    let mut keys: Vec<(Option<Event>, u32)> = vec![(None, 1500)];
    for _ in 0..2 {
        keys.extend(WALK.iter().map(|&(e, ms)| (Some(e), ms)));
        keys.extend([(Some(P), 500), (Some(P), 500), (Some(S), 900), (Some(S), 2000)]);
    }
    let mut shown = 0u8;
    for (n, &(ev, ms)) in keys.iter().enumerate() {
        if let Some(ev) = ev {
            menu.update(ev, &mut state).unwrap();
            // a new language: the menu starts again in it, as the board
            if !menu.editing() && state.language != shown {
                shown = state.language;
                menu.set_ui(if shown == 0 { &UI_EN } else { &UI_ZH });
                menu.update(Event::Refresh, &mut state).unwrap();
            }
        }
        let mut pnm = String::new();
        menu.print(Print::Pnm, &mut state, &mut pnm).unwrap();
        let start = pnm.find("P3").expect("a PNM");
        let end = pnm.rfind(minimal_ui::print::PNM_END).unwrap_or(pnm.len());
        std::fs::write(format!("{dir}/{n:03}-{ms}.pnm"), &pnm[start..end]).unwrap();
    }
    println!("{} frames in {dir}", keys.len());
}

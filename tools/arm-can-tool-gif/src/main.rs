// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The frames of the GIF of arm_can_tool's menus: a key sequence through
//! the menus, on the simulator of the ST7789, as the board draws them; a
//! new language follows as on the board (boards/arm-can-tool, `follow`).
//! Each frame a PNM, NNN-MS.pnm: its number and how long it shows.
//!
//!     cargo run --release -- DIR

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len};
use minimal_ui::sim::{model, NoDelay};
use minimal_ui::{Display, Event, Memory, Menu, Panel, Print, Rgb444, SpiBus};

mod fonts {
    include!(concat!(env!("OUT_DIR"), "/fonts.rs"));
}

mod tool {
    include!("../../../minimal-ui-demo/demo/arm_can_tool.rs");
}
use tool::{Page, Tool, LANGUAGE_OK, SCREEN, UI_EN, UI_ZH};

use Event::{Back, Next as N, Prev as P, Select as S};

/// the sequence: an event, then how long its frame shows (ms)
const KEYS: &[(Option<Event>, u32)] = &[
    (None, 1500),
    // MODE: the option in its edit mode, through the modes and back
    (Some(S), 700), (Some(S), 700), (Some(N), 700), (Some(N), 700), (Some(P), 700), (Some(P), 700), (Some(S), 700),
    (Some(Back), 900),
    // STARTUP: the scroll group of nine checkboxes, six shown, to the end
    (Some(N), 700), (Some(S), 700),
    (Some(N), 500), (Some(N), 500), (Some(N), 500), (Some(N), 500), (Some(N), 500), (Some(N), 500), (Some(N), 500), (Some(N), 500),
    (Some(S), 700), (Some(N), 900), (Some(Back), 900),
    // DISPLAY: the brightness down and up again, then the language:
    // Chinese, on the form LANGUAGE changed back, its OK to the main menu
    (Some(N), 500), (Some(N), 500), (Some(N), 500), (Some(N), 700), (Some(S), 700),
    (Some(N), 700), (Some(S), 700),
    (Some(P), 400), (Some(P), 400), (Some(P), 400), (Some(P), 400), (Some(P), 400), (Some(P), 400),
    (Some(N), 400), (Some(N), 400), (Some(N), 400), (Some(N), 700), (Some(S), 700),
    (Some(P), 700), (Some(S), 700), (Some(N), 700), (Some(S), 1400),
    (Some(P), 700), (Some(S), 700), (Some(N), 700), (Some(S), 1000), (Some(S), 900),
    // ABOUT: prev wraps to the last entry
    (Some(P), 900), (Some(S), 2500),
];

fn ram() -> u32 {
    // the free RAM of the board after start (boards/arm-can-tool)
    80 * 1024
}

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
    let mut state = Tool::new("Nov 21 2026", ram, |_| {});
    let mut menu: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, mem, &UI_EN);
    menu.update(Event::Refresh, &mut state).unwrap();
    let mut shown = 0u8;
    for (n, &(ev, ms)) in KEYS.iter().enumerate() {
        if let Some(ev) = ev {
            menu.update(ev, &mut state).unwrap();
            // a new language, once no longer edited: as the board
            if !menu.editing() && state.settings.language != shown {
                shown = state.settings.language;
                menu.set_ui(if shown == 1 { &UI_ZH } else { &UI_EN });
                menu.goto(Page::Language, LANGUAGE_OK, &mut state);
                menu.update(Event::Refresh, &mut state).unwrap();
            }
        }
        state.take_hooks();
        let mut pnm = String::new();
        menu.print(Print::Pnm, &mut state, &mut pnm).unwrap();
        let start = pnm.find("P3").expect("a PNM");
        let end = pnm.rfind(minimal_ui::print::PNM_END).unwrap_or(pnm.len());
        std::fs::write(format!("{dir}/{n:03}-{ms}.pnm"), &pnm[start..end]).unwrap();
    }
    println!("{} frames in {dir}", KEYS.len());
}

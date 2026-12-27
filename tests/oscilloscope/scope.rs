// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

// The oscilloscope example: a picture beside the menu (Item::Picture,
// App::draw()). One trace, y = sin(x) + 1/3 sin(3x + φ), φ drifting while
// running; anti-aliased segments, stopped and running. Right of the graph
// the minimum of an oscilloscope: the time base, the volts a division,
// run and stop, the frames a second. Only the rows of the trace are sent:
// the larger V/div, the fewer rows, the more frames a second.
//
// Included by examples/oscilloscope.rs, tests/scope.rs and the boards; the
// including file gives the module `fonts` (NOTO_SC_24, ICONS_20) and uses
// minimal_ui::{App, Edit, Field, Font, Form, Frame, Item, Screen,
// Ui, ink} and minimal_draw::line::Line. The theme, with the ink `trace`:
// theme/oscilloscope.toml, made into theme/oscilloscope.rs by
// tools/minimal-ui-theme, the module `theme` here.

/// the theme of the oscilloscope: its colours, its inks
pub mod theme {
    include!("theme/oscilloscope.rs");
}
use theme::inks;

/// the screen: 280 x 240, the 240 x 280 panel in landscape, no status
/// row; all content
#[cfg(not(feature = "round"))]
pub static SCREEN: Screen = Screen { width_px: 280, height_px: 240, status_tile_rows: 0, title_tile_rows: 0, back_tile_rows: 0 };
/// the screen with the feature round: the round 240 x 240 glass (the
/// GC9A01 of the Sunton), no status row; all content
#[cfg(feature = "round")]
pub static SCREEN: Screen = Screen { width_px: 240, height_px: 240, status_tile_rows: 0, title_tile_rows: 0, back_tile_rows: 0 };

/// the graph: the left 200 columns, the whole height; the column of the
/// fields the 80 at the right
#[cfg(not(feature = "round"))]
const GRAPH_W: usize = 200;
#[cfg(not(feature = "round"))]
const GRAPH_H: i32 = 240;
#[cfg(not(feature = "round"))]
const GRAPH_Y: i32 = 0;
/// round: the graph in the widest rows of the circle, rows 64 to 175, the
/// whole width; the fields above and below it
#[cfg(feature = "round")]
const GRAPH_W: usize = 240;
#[cfg(feature = "round")]
const GRAPH_H: i32 = 112;
#[cfg(feature = "round")]
const GRAPH_Y: i32 = 64;

/// the trace's width, pixels
const TRACE_W: i32 = 2;

/// the phase step a frame while running, of 256 a period
const PHASE_STEP: u8 = 4;

/// the time bases: their texts, the step of x a column (256 a period)
const TDIV: &[&str] = &["1ms", "2ms", "5ms"];
const TDIV_STEP: [u16; 3] = [1, 2, 5];

/// the volts a division: their texts, the trace's height, ±4/3 of the
/// table's 16384 to ±112, ±56, ±22 pixels on a graph 240 high; in
/// proportion on another
const VDIV: &[&str] = &["1V", "2V", "5V"];
const VDIV_MUL: [i32; 3] = [168 * GRAPH_H / 240, 84 * GRAPH_H / 240, 34 * GRAPH_H / 240];

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Scope,
}
#[derive(Clone, Copy)]
pub enum Flag {
    Run,
}
#[derive(Clone, Copy)]
pub enum Sel {
    TDiv,
    VDiv,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Txt {
    Fps,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Pic {
    Trace,
}
#[derive(Clone, Copy)]
pub enum No {}

/// sin(k · 90° / 64) · 16384, k 0 to 64: a quarter wave
const SIN: [i16; 65] = [
    0, 402, 804, 1205, 1606, 2006, 2404, 2801, 3196, 3590, 3981, 4370, 4756, 5139, 5520, 5897, 6270, 6639, 7005, 7366, 7723, 8076, 8423, 8765,
    9102, 9434, 9760, 10080, 10394, 10702, 11003, 11297, 11585, 11866, 12140, 12406, 12665, 12916, 13160, 13395, 13623, 13842, 14053, 14256,
    14449, 14635, 14811, 14978, 15137, 15286, 15426, 15557, 15679, 15791, 15893, 15986, 16069, 16143, 16207, 16261, 16305, 16340, 16364, 16379,
    16384,
];

/// sin(i · 360° / 256) · 16384
fn sin(i: u16) -> i32 {
    let i = (i & 255) as usize;
    if i < 64 {
        SIN[i] as i32
    } else if i < 128 {
        SIN[128 - i] as i32
    } else if i < 192 {
        -(SIN[i - 128] as i32)
    } else {
        -(SIN[256 - i] as i32)
    }
}

/// The state of the oscilloscope.
pub struct Scope {
    pub run: bool,
    /// the time base, an index of TDIV
    pub tdiv: u8,
    /// the volts a division, an index of VDIV
    pub vdiv: u8,
    /// φ, of 256 a period
    pub phase: u8,
    /// the frames a second shown, measured by the board (measured()); 0
    /// none
    pub fps: u16,
    /// the frames a second averaged, times 16
    fps16: u32,
    /// the average to restart, after a change of the menu
    fresh: bool,
    /// the picture to be sent again (menu.dirty(), its rows by rows()):
    /// set by a change of the menu, taken by the main loop
    pub stale: bool,
    /// the trace, a sample a column: the screen's y doubled (a pixel's
    /// centre 2y + 1)
    ys: [i16; GRAPH_W],
    /// the pixel rows of the screen of the trace, its width and its edge
    /// included
    lo: u16,
    hi: u16,
    /// the pixel rows of the trace on the screen, sent last
    shown_lo: u16,
    shown_hi: u16,
}

impl Scope {
    pub fn new() -> Self {
        let mut s = Scope { run: false, tdiv: 1, vdiv: 0, phase: 0, fps: 0, fps16: 0, fresh: true, stale: false, ys: [0; GRAPH_W], lo: 0, hi: 0, shown_lo: 0, shown_hi: 0 };
        s.samples();
        // the first update draws the whole screen
        (s.shown_lo, s.shown_hi) = (s.lo, s.hi);
        s
    }

    /// The frames counted over us microseconds, a second or more, by the
    /// board, into the average: a quarter of the way to the new rate; after
    /// a change of the menu the new rate itself. Whether the fps shown
    /// changed: only when the average is more than 1 from it. At most 268
    /// frames.
    pub fn measured(&mut self, frames: u32, us: u32) -> bool {
        let rate16 = frames * 16_000_000 / us;
        if self.fresh {
            self.fps16 = rate16;
            self.fresh = false;
        } else if rate16 > self.fps16 {
            self.fps16 += (rate16 - self.fps16) / 4;
        } else {
            self.fps16 -= (self.fps16 - rate16) / 4;
        }
        let shown = self.fps as u32 * 16;
        if self.fps16 > shown + 16 || self.fps16 + 16 < shown {
            self.fps = ((self.fps16 + 8) / 16) as u16;
            return true;
        }
        false
    }

    /// The pixel rows to send after the samples changed: those of the
    /// trace on the screen and of the new one, which is then on the screen.
    pub fn rows(&mut self) -> (u16, u16) {
        let (lo, hi) = (self.lo.min(self.shown_lo), self.hi.max(self.shown_hi));
        (self.shown_lo, self.shown_hi) = (self.lo, self.hi);
        (lo, hi)
    }

    /// The samples of the trace anew, from the time base, the volts a
    /// division and φ.
    pub fn samples(&mut self) {
        let step = TDIV_STEP[self.tdiv as usize];
        let mul = VDIV_MUL[self.vdiv as usize];
        let mut x: u16 = 0;
        let mut x3 = self.phase as u16;
        let (mut min, mut max) = (2 * (GRAPH_Y + GRAPH_H), 0);
        let mut c = 0;
        while c < GRAPH_W {
            let s = sin(x) + sin(x3) / 3;
            // around the graph's middle, doubled
            let y = 2 * GRAPH_Y + GRAPH_H - ((s * mul) >> 14);
            self.ys[c] = y as i16;
            if y < min {
                min = y;
            }
            if y > max {
                max = y;
            }
            x = x.wrapping_add(step);
            x3 = x3.wrapping_add(3 * step);
            c += 1;
        }
        // the rows: the trace's width each side, a pixel more for its edge
        self.lo = ((min - 2 * TRACE_W) / 2 - 1).max(GRAPH_Y) as u16;
        self.hi = ((max + 2 * TRACE_W) / 2 + 1).min(GRAPH_Y + GRAPH_H - 1) as u16;
    }

    /// A frame while running: φ a step on, the samples anew. Whether the
    /// picture is to be sent again.
    pub fn frame(&mut self) -> bool {
        if !self.run {
            return false;
        }
        self.phase = self.phase.wrapping_add(PHASE_STEP);
        self.samples();
        true
    }
}

impl Default for Scope {
    fn default() -> Self {
        Self::new()
    }
}

impl App for Scope {
    type Page = Page;
    type Flag = Flag;
    type Num = No;
    type Sel = Sel;
    type Txt = Txt;
    type Level = No;
    type List = No;
    type Exit = No;
    type Picture = Pic;
    type Theme = theme::Theme;
    const EDIT: Edit = Edit::Select;

    fn flag(&mut self, _id: Flag) -> &mut bool {
        &mut self.run
    }
    fn sel(&mut self, id: Sel) -> &mut u8 {
        match id {
            Sel::TDiv => &mut self.tdiv,
            Sel::VDiv => &mut self.vdiv,
        }
    }
    fn text(&mut self, _id: Txt, out: &mut dyn core::fmt::Write) {
        if self.fps > 0 {
            let _ = core::fmt::Write::write_fmt(out, format_args!("{} fps", self.fps));
        }
    }
    fn changed(&mut self, _field: Field<Self>) {
        // the time base, the volts a division: the trace anew; run, stop:
        // the same trace, its rows sent again; the frames a second from
        // the next count
        self.samples();
        self.stale = true;
        self.fresh = true;
    }

    fn draw<const D: u32, const W: usize, const H: usize>(&mut self, _id: Pic, f: &mut Frame<'_, D, W, H>) {
        let trace = const { ink::<D>(inks::TRACE) };
        // the strip's rows, doubled
        let (r0, r1) = (2 * f.y0(), 2 * (f.y0() + H as i32) - 1);
        // anti-aliased, stopped and running: while running a solid trace
        // saves 0.3 to 1.2 % of a frame, no frame a second
        let mut c = 0;
        while c + 1 < GRAPH_W {
            let (a, b) = (self.ys[c] as i32, self.ys[c + 1] as i32);
            // a segment not in the strip: not built
            let (lo, hi) = if a < b { (a, b) } else { (b, a) };
            if hi + 2 * TRACE_W >= r0 && lo - 2 * TRACE_W <= r1 {
                let x2 = 2 * c as i32 + 1;
                Line::new(x2, a, x2 + 2, b, TRACE_W).draw(f, &trace);
            }
            c += 1;
        }
    }
}

const GRAPH: Item<Scope> = Item::Picture { x: 0, y: GRAPH_Y as u16, w: GRAPH_W as u16, h: GRAPH_H as u16, id: Pic::Trace };

#[cfg(not(feature = "round"))]
const ITEMS: &[Item<Scope>] = &[
    GRAPH,
    Item::Label { x: 208, y: 24, text: "T/div" },
    Item::Option { x: 208, y: 56, id: Sel::TDiv, width: 56, options: TDIV },
    Item::Label { x: 208, y: 88, text: "V/div" },
    Item::Option { x: 208, y: 120, id: Sel::VDiv, width: 56, options: VDIV },
    Item::Label { x: 208, y: 152, text: "Run" },
    Item::Check { x: 208, y: 184, id: Flag::Run, text: "" },
    Item::Text { x: 208, y: 216, label: "", id: Txt::Fps },
];
/// round: T/div and V/div above the graph, Run and the fps below it, in
/// the circle; no labels, the values say what each field is
#[cfg(feature = "round")]
const ITEMS: &[Item<Scope>] = &[
    GRAPH,
    Item::Option { x: 64, y: 48, id: Sel::TDiv, width: 48, options: TDIV },
    Item::Option { x: 136, y: 48, id: Sel::VDiv, width: 48, options: VDIV },
    Item::Check { x: 48, y: 200, id: Flag::Run, text: "Run" },
    Item::Text { x: 144, y: 200, label: "", id: Txt::Fps },
];

pub static UI: Ui<Scope> = Ui {
    forms: &[Form {
        id: Page::Scope,
        items: ITEMS,
    }],
    font: Font(&fonts::NOTO_SC_24),
    icons: Font(&fonts::ICONS_20),
    status: &[],
    line_tile_rows: 4,
};

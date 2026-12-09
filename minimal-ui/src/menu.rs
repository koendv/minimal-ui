// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The menu: the forms of a user interface on the display, one event at a
//! time. The behaviour of mui (mui.c) and its fields (mui_u8g2.c) of
//! mui_2bpp, on typed forms: the focus, the edit mode, the forms gone to and
//! come back from, the cursor kept per form; partial updates as the demo of
//! mui_2bpp (menu.c): a key draws and sends the tile rows of the field that
//! had the focus and of the field that has it, and of the fields that show
//! a value it changed; the whole screen when a form changes or a list
//! scrolls. A scroll group stays where it was left, while its form is
//! shown. What is to be sent is one span of tile rows, the lowest and the
//! highest, as clut-dma; nothing when it is empty, nothing while no form is
//! shown (after an exit the display is the application's).

use crate::canvas::Canvas;
use crate::clut::{Clut, PixelFormat, Rgb444};
use crate::display::{Bus, Display, Request};
use crate::font::{Font, Glyph};
use crate::fonts;
use crate::layout::{self, Layout, bar_rows};
#[cfg(any(feature = "view", feature = "image"))]
use crate::print;
use crate::roles::{self, mark_bar, mark_tiles, reset_map, tile_rows};
use crate::screen::{Screen, buffer_len, map_len};
use crate::ui::{Action, App, Base, Edit, Event, Field, Form, Format, Item, Rows, Ui, Width, number};
use core::fmt::Write;

/// The memory the application lends: the bitmap and the tile map, of the
/// same number of tile rows, one to all (screen::buffer_len, map_len). The
/// transmit buffers are the bus's. With the feature clut-dma a bitmap of
/// two tile rows is two halves in ping-pong (DESIGN.md, clut-dma).
pub struct Memory<'a> {
    pub bitmap: &'a mut [u8],
    pub map: &'a mut [u8],
}

// the flags of a bar, as u8g2_DrawButtonFrame()
const BTN_BW1: u8 = 0x01;
const BTN_INV: u8 = 0x20;
const BTN_XFRAME: u8 = 0x80;

/// Draw every item in every pass (true), or only the items whose tile rows
/// meet the pass (false): an item draws only in its tile rows (DESIGN.md,
/// An item draws only in its tile rows). Changed here, to compare.
const DRAW_ALL: bool = false;

/// The tile rows of a line with baseline y: from the tile row where the bar
/// of a field begins (text font: ascent a, descent d, the padding), line
/// tile rows (Ui::line_tile_rows). None if off the screen.
fn line_at(s: &Screen, y: i32, a: i32, d: i32, line: u16) -> Option<(u16, u16)> {
    let (top, h) = bar_rows(y, a, d);
    let (first, _) = tile_rows(s, top, h)?;
    Some((first, (first + line - 1).min(s.tile_rows() - 1)))
}

/// The tile rows of an item: its line; a scroll group from its first row
/// to its last shown, pitch pixels (whole tiles) apart.
fn item_tile_rows<A: App>(s: &Screen, item: &Item<A>, a: i32, d: i32, line: u16, pitch: u16) -> Option<(u16, u16)> {
    let (first, last) = line_at(s, item.y() as i32, a, d, line)?;
    let more = match *item {
        Item::Scroll { visible, .. } => (visible as u16).saturating_sub(1) * pitch / 8,
        _ => 0,
    };
    Some((first, (last + more).min(s.tile_rows() - 1)))
}

/// Whether an item is drawn in the pass of tile rows page_tile_row ..
/// end_tile_row - 1: always if DRAW_ALL, else if its tile rows meet them.
#[allow(clippy::too_many_arguments)]
fn in_pass<A: App>(s: &Screen, item: &Item<A>, a: i32, d: i32, line: u16, pitch: u16, page_tile_row: u16, end_tile_row: u16) -> bool {
    DRAW_ALL || item_tile_rows(s, item, a, d, line, pitch).is_some_and(|(first, last)| first < end_tile_row && last >= page_tile_row)
}

// the messages to a field, as mui
#[derive(Clone, Copy, PartialEq, Eq)]
enum Msg {
    FormStart,
    FormEnd,
    CursorEnter,
    CursorSelect,
    ValueIncrement,
    ValueDecrement,
    CursorLeave,
    EventNext,
    EventPrev,
}

/// What takes a pass that was drawn: the display, or a printer; with the
/// tile row at the start of the bitmap and the rows of the pass.
type Sink<'s, M, E> = dyn FnMut(&mut M, u16, u16, u16) -> Result<(), E> + 's;

/// How the screen is printed: braille with the feature view, PNM with the
/// feature image.
#[cfg(any(feature = "view", feature = "image"))]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Print {
    /// braille, 2 x 4 pixels a character
    #[cfg(feature = "view")]
    Braille,
    /// a PNM bitmap, P3, maxval 15
    #[cfg(feature = "image")]
    Pnm,
}

/// Back goes back through four forms, as mui (mui.h, MUI_MENU_LAST_FORM_STACK_SIZE);
/// a fifth level forgets the oldest
pub(crate) const STACK: usize = 4;
const CACHE: usize = 4;

pub struct Menu<'a, A: App, B, F: PixelFormat = Rgb444> {
    screen: &'static Screen,
    display: Display<B, F>,
    mem: Memory<'a>,
    ui: &'static Ui<A>,
    clut: &'static Clut,
    /// the form shown, an index of ui.forms
    form: Option<usize>,
    /// the item with the focus, an index of the items of the form
    focus: Option<usize>,
    /// with the focus on a scroll group: the row
    row: u16,
    /// the first row shown of the scroll group of the form
    top: u16,
    is_mud: bool,
    /// the lowest and the highest tile row to send, as clut-dma; none when
    /// lo is above hi
    lo_tile_row: u16,
    hi_tile_row: u16,
    /// the forms gone from: form, cursor position
    stack: [(usize, u16); STACK],
    stack_pos: i8,
    /// the cursor kept per form
    cache_form: [Option<usize>; CACHE],
    cache_pos: [u16; CACHE],
    cache_last: usize,
    exit: Option<A::Exit>,
    /// the first form to enter, at the next update or print, where the
    /// state is: the start, another user interface
    start: bool,
}

/// The run of a text: the pen moves by the advance of each glyph; its
/// width ends at the ink of the last glyph, as Font::text_width() (u8g2).
#[derive(Clone, Copy, Default)]
struct Run {
    pen: i32,
    end: i32,
}

impl Run {
    fn add(&mut self, g: &Glyph) {
        self.end = if g.w != 0 { self.pen + g.x as i32 + g.w as i32 } else { self.pen + g.advance as i32 };
        self.pen += g.advance as i32;
    }
}

/// A text the state writes, drawn as it comes, from x, into the canvas;
/// without a canvas, only measured: its run.
struct Pen<'a, 'b> {
    c: Option<&'a mut Canvas<'b>>,
    font: Font,
    x: i32,
    y: i32,
    run: Run,
    /// something written
    any: bool,
}

impl Pen<'_, '_> {
    /// A pen that measures.
    fn measure(font: Font) -> Self {
        Pen { c: None, font, x: 0, y: 0, run: Run::default(), any: false }
    }
}

impl Write for Pen<'_, '_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for ch in s.chars() {
            if let Some(g) = self.font.glyph(ch as u32) {
                if let Some(c) = self.c.as_deref_mut() {
                    c.draw_glyph(self.x + self.run.pen, self.y, &g);
                }
                self.run.add(&g);
            }
        }
        self.any |= !s.is_empty();
        Ok(())
    }
}

/// What writes a text: the state, or a text of the forms.
type Text<'t> = dyn FnMut(&mut dyn Write) + 't;

/// The pen at x, y: write; the width of the text, whether anything was
/// written.
fn draw_written(c: &mut Canvas, font: Font, x: i32, y: i32, write: &mut Text) -> (i32, bool) {
    let mut pen = Pen { c: Some(c), font, x, y, run: Run::default(), any: false };
    write(&mut pen);
    (pen.run.end, pen.any)
}

impl<'a, A: App, B: Bus, F: PixelFormat> Menu<'a, A, B, F> {
    /// The menu on the first form of ui; nothing drawn yet. The display is
    /// initialised (Display::init()).
    pub fn new(screen: &'static Screen, display: Display<B, F>, mem: Memory<'a>, ui: &'static Ui<A>) -> Self {
        let m = Menu {
            screen,
            display,
            mem,
            ui,
            clut: F::LIGHT,
            form: None,
            focus: None,
            row: 0,
            top: 0,
            is_mud: false,
            lo_tile_row: u16::MAX,
            hi_tile_row: 0,
            stack: [(0, 0); STACK],
            stack_pos: -1,
            cache_form: [None; CACHE],
            cache_pos: [0; CACHE],
            cache_last: 0,
            exit: None,
            start: true,
        };
        m.check_ids();
        m.check_memory();
        m
    }

    /// The bitmap whole tile rows, one to all, and the tile map of the same
    /// tile rows.
    fn check_memory(&self) {
        let s = self.screen;
        let (bitmap, map) = (self.mem.bitmap.len(), self.mem.map.len());
        let tile_rows = bitmap / buffer_len(s.width_px, 1);
        assert!(
            tile_rows >= 1 && tile_rows <= s.tile_rows() as usize && bitmap == buffer_len(s.width_px, tile_rows as u16),
            "minimal-ui: the bitmap is not 1 to all tile rows of the screen (buffer_len)"
        );
        assert!(map == map_len(s.width_px, tile_rows as u16), "minimal-ui: the tile map is not of the tile rows of the bitmap (map_len)");
    }

    /// Ping-pong: with the feature clut-dma, a bitmap of two tile rows (not
    /// the whole screen) is two halves of one tile row; the next half is
    /// drawn while the engine sends the one before.
    fn ping_pong(&self) -> bool {
        cfg!(feature = "clut-dma") && self.mem.bitmap.len() == buffer_len(self.screen.width_px, 2) && self.screen.tile_rows() > 2
    }

    /// Form ids used twice: check() finds them at compile time, this for an
    /// application that does not call it.
    fn check_ids(&self) {
        let forms = self.ui.forms;
        for (i, f) in forms.iter().enumerate() {
            assert!(!forms[i + 1..].iter().any(|g| g.id == f.id), "minimal-ui: a form id used twice");
        }
    }

    /// Another user interface (another language): its first form; the
    /// whole screen at the next update.
    pub fn set_ui(&mut self, ui: &'static Ui<A>) {
        self.ui = ui;
        self.check_ids();
        self.form = None;
        self.focus = None;
        self.stack_pos = -1;
        self.cache_form = [None; CACHE];
        self.cache_pos = [0; CACHE];
        self.cache_last = 0;
        self.start = true;
        self.dirty_all();
    }

    /// The application goes to a form, the cursor on its field-th field;
    /// the whole screen at the next update.
    pub fn goto(&mut self, page: A::Page, field: u8, state: &mut A) {
        if let Some(f) = self.find_form(page) {
            self.enter_form(f, field as u16, state);
        }
    }

    /// A value is being edited (the edit mode of Edit::UpDown).
    pub fn editing(&self) -> bool {
        self.is_mud
    }

    pub fn display(&mut self) -> &mut Display<B, F> {
        &mut self.display
    }

    /// An event: applied, and drawn and sent before it returns. An exit
    /// button returns its code.
    pub fn update(&mut self, ev: Event, state: &mut A) -> Result<Option<A::Exit>, B::Error> {
        self.exit = None;
        self.enter_pending(state);
        match ev {
            Event::Next | Event::Prev | Event::Select | Event::Up | Event::Down if self.form.is_none() => {
                // after an exit: the form that was left
                self.restore_form(state);
                self.dirty_all();
            }
            Event::Next | Event::Prev | Event::Select | Event::Up | Event::Down => {
                let old = self.focus_y();
                let top = self.top;
                match ev {
                    Event::Next => self.next_field(state),
                    Event::Prev => self.prev_field(state),
                    Event::Select => {
                        self.send_focus(Msg::CursorSelect, state);
                    }
                    Event::Up => {
                        self.send_focus(Msg::ValueIncrement, state);
                    }
                    _ => {
                        self.send_focus(Msg::ValueDecrement, state);
                    }
                }
                self.dirty_focus(old, top);
            }
            Event::Tap { .. } | Event::Back | Event::Step { .. } | Event::Move { .. } if self.form.is_none() => {
                self.restore_form(state);
                self.dirty_all();
            }
            Event::Tap { x, y } => {
                let old = self.focus_y();
                let top = self.top;
                self.tap(x as i32, y as i32, state);
                self.dirty_focus(old, top);
            }
            Event::Move { down, n } => {
                self.is_mud = false;
                let old = self.focus_y();
                let top = self.top;
                for _ in 0..n {
                    if self.at_end(down, state) {
                        break;
                    }
                    if down {
                        self.next_field(state);
                    } else {
                        self.prev_field(state);
                    }
                }
                self.dirty_focus(old, top);
            }
            Event::Back => {
                self.is_mud = false;
                self.restore_form(state);
                self.dirty_all();
            }
            Event::Step { up, size } => {
                let old = self.focus_y();
                let top = self.top;
                if let Some(i) = self.focus {
                    self.step_by(i, up, size, state);
                }
                self.dirty_focus(old, top);
            }
            Event::Home => self.home(state),
            Event::Refresh => {
                self.fit_list(state);
                self.dirty_all();
            }
            Event::Status => {
                let s = self.screen.status_tile_rows as u16;
                if s > 0 {
                    self.dirty_rows(0, s - 1);
                }
            }
            Event::Light => {
                self.clut = F::LIGHT;
                self.dirty_all();
            }
            Event::Dark => {
                self.clut = F::DARK;
                self.dirty_all();
            }
        }
        // no form shown, after an exit: the display is the application's,
        // nothing drawn; the next key brings the form back, whole
        if self.form.is_some() {
            self.draw(state)?;
        } else {
            self.clean();
        }
        Ok(self.exit)
    }

    /*=== the tile rows of an update ===*/

    /// The span widened by tile rows first_tile_row ..= last_tile_row.
    fn dirty_rows(&mut self, first_tile_row: u16, last_tile_row: u16) {
        if first_tile_row < self.lo_tile_row {
            self.lo_tile_row = first_tile_row;
        }
        if last_tile_row > self.hi_tile_row {
            self.hi_tile_row = last_tile_row;
        }
    }

    /// The whole screen.
    fn dirty_all(&mut self) {
        self.dirty_rows(0, self.screen.tile_rows() - 1);
    }

    /// Nothing to send.
    fn clean(&mut self) {
        self.lo_tile_row = u16::MAX;
        self.hi_tile_row = 0;
    }

    /// The rows of the field that had the focus (old, with the group's
    /// first row top) and of the field that has it; the whole screen when a
    /// group scrolled or a row is not known. A new form has marked it
    /// already (send_field()).
    fn dirty_focus(&mut self, old: Option<u16>, top: u16) {
        let new = self.focus_y();
        if self.top != top || !(self.dirty_field(old) && self.dirty_field(new)) {
            self.dirty_all();
        }
    }

    /// The baseline of the item with the focus; of a scroll group, of its
    /// row.
    fn focus_y(&self) -> Option<u16> {
        let item = self.items()[self.focus?];
        Some(match item {
            Item::Scroll { y, .. } => y + (self.row - self.top) * self.pitch(),
            _ => item.y(),
        })
    }

    /// The rows of a scroll group: one bar apart, in whole tiles.
    fn pitch(&self) -> u16 {
        let f = self.ui.font;
        layout::pitch(f.ascent(), f.descent()) as u16
    }

    /// The item a message to item i goes to: of a scroll group of items,
    /// the row with the focus.
    fn target(&self, i: usize) -> Item<A> {
        match self.items()[i] {
            Item::Scroll { rows: Rows::Items(rows), .. } => rows[(self.row as usize).min(rows.len() - 1)],
            item => item,
        }
    }

    /// The number of rows of a scroll group; 0 for another item.
    fn row_count(item: &Item<A>, state: &mut A) -> u16 {
        match item {
            Item::Scroll { rows: Rows::Items(r), .. } => r.len() as u16,
            Item::Scroll { rows: Rows::Choice { options, .. }, .. } => options.len() as u16,
            Item::Scroll { rows: Rows::List(id), .. } => state.list_len(*id),
            _ => 0,
        }
    }

    /// The focus came to item i: of a scroll group, its first row, or, from
    /// below, its last.
    fn focus_on(&mut self, i: usize, from_below: bool, state: &mut A) {
        let item = self.items()[i];
        if let Item::Scroll { visible, .. } = item {
            let n = Self::row_count(&item, state).max(1);
            if from_below {
                self.row = n - 1;
                self.top = n.saturating_sub(visible as u16);
            } else {
                self.row = 0;
                self.top = 0;
            }
        }
    }

    /// A list from the state that shrank: the view of the form's list
    /// group inside the list (top at most n - visible), and with the focus
    /// on the group, its row the one focused if still there, else the last
    /// left (then always in view); all the rows of the group drawn again,
    /// the removed ones too.
    fn fit_list(&mut self, state: &mut A) {
        for (i, item) in self.items().iter().enumerate() {
            if let Item::Scroll { y, visible, rows: Rows::List(id), .. } = *item {
                let n = state.list_len(id);
                self.top = self.top.min(n.saturating_sub(visible as u16));
                if self.focus == Some(i) {
                    self.row = self.row.min(n.saturating_sub(1));
                }
                self.dirty_group(y, visible, self.pitch());
            }
        }
    }

    /// The rows of the bar of an item with baseline y, as the focus marks
    /// them; false if not known.
    fn dirty_field(&mut self, y: Option<u16>) -> bool {
        let Some(y) = y else { return true };
        let y = y as i32;
        let font = self.ui.font;
        let (a, d) = (font.ascent(), font.descent());
        match line_at(self.screen, y, a, d, self.ui.line_tile_rows) {
            Some((first_tile_row, last_tile_row)) => {
                self.dirty_rows(first_tile_row, last_tile_row);
                true
            }
            None => false,
        }
    }

    /// The rows of every field of the form that shows the variable var,
    /// found by the address its id names in the state (no comparison of
    /// ids): a field, its rows; a row of a scroll group of items, its rows if
    /// shown; a choice or a list group of that variable, all its rows shown
    /// (the marks of more rows change); the whole screen when rows are not
    /// known.
    fn dirty_variable(&mut self, var: Var, state: &mut A) {
        let pitch = self.pitch();
        for item in self.items() {
            match *item {
                Item::Scroll { y, visible, rows, .. } => match rows {
                    Rows::Items(r) => {
                        for k in self.top..(self.top + visible as u16).min(r.len() as u16) {
                            if Self::variable(&r[k as usize], state) == Some(var) && !self.dirty_field(Some(y + (k - self.top) * pitch)) {
                                self.dirty_all();
                            }
                        }
                    }
                    Rows::Choice { id, .. } => {
                        if Var::Sel(state.sel(id)) == var {
                            self.dirty_group(y, visible, pitch);
                        }
                    }
                    Rows::List(id) => {
                        if Var::List(state.list_sel(id)) == var {
                            self.dirty_group(y, visible, pitch);
                        }
                    }
                },
                _ => {
                    if Self::variable(item, state) == Some(var) && !self.dirty_field(Some(item.y())) {
                        self.dirty_all();
                    }
                }
            }
        }
    }

    /// All the rows shown of a scroll group; the whole screen when not known.
    fn dirty_group(&mut self, y: u16, visible: u8, pitch: u16) {
        if !(0..visible as u16).all(|k| self.dirty_field(Some(y + k * pitch))) {
            self.dirty_all();
        }
    }

    /// The variable the id of a field names: its kind and its address.
    fn variable(item: &Item<A>, state: &mut A) -> Option<Var> {
        Some(match *item {
            Item::Check { id, .. } => Var::Flag(state.flag(id)),
            Item::Number { id, .. } | Item::Bar { id, .. } | Item::Char { id, .. } => Var::Num(state.num(id)),
            Item::Radio { id, .. } | Item::Option { id, .. } | Item::Choose { id, .. } => Var::Sel(state.sel(id)),
            Item::ListLine { id, .. } | Item::ListChoose { id, .. } => Var::List(state.list_sel(id)),
            _ => return None,
        })
    }

    /*=== the forms, as mui.c ===*/

    fn items(&self) -> &'static [Item<A>] {
        match self.form {
            Some(f) => self.ui.forms[f].items,
            None => &[],
        }
    }

    fn find_form(&self, page: A::Page) -> Option<usize> {
        self.ui.forms.iter().position(|f: &Form<A>| f.id == page)
    }

    fn first_selectable(&self) -> Option<usize> {
        self.items().iter().position(|i| i.selectable())
    }

    /// the position of the focus among the fields the cursor can take
    fn cursor_position(&self, state: &mut A) -> u16 {
        let mut stops = |i: &Item<A>| match i {
            // an empty list: one stop, its first row
            Item::Scroll { rows: Rows::List(_), .. } => Self::row_count(i, &mut *state).max(1) as usize,
            Item::Scroll { .. } => Self::row_count(i, &mut *state) as usize,
            i if i.selectable() => 1,
            _ => 0,
        };
        match self.focus {
            Some(f) => {
                let before: usize = self.items()[..f].iter().map(&mut stops).sum();
                let row = if let Item::Scroll { .. } = self.items()[f] { self.row as usize } else { 0 };
                (before + row) as u16
            }
            None => 0,
        }
    }

    fn send_focus(&mut self, msg: Msg, state: &mut A) {
        if let Some(i) = self.focus {
            self.send(i, msg, state);
        }
    }

    fn cursor_enter(&mut self, state: &mut A) {
        self.is_mud = false;
        if let Some(i) = self.focus {
            self.send(i, Msg::CursorEnter, state);
        }
    }

    fn enter_form(&mut self, form: usize, initial: u16, state: &mut A) {
        self.leave_form(state);
        // a new form: nothing is being edited (mui keeps the flag until a
        // field takes the cursor)
        self.is_mud = false;
        self.dirty_all();
        self.focus = None;
        self.row = 0;
        self.top = 0;
        self.form = Some(form);
        // a form entered: the start no longer pending (a goto before the
        // first update)
        self.start = false;
        state.enter(self.ui.forms[form].id);
        for i in 0..self.items().len() {
            self.send(i, Msg::FormStart, state);
        }
        self.focus = self.first_selectable();
        if let Some(i) = self.focus {
            self.focus_on(i, false, state);
        }
        for _ in 0..initial {
            self.next_field(state);
        }
        self.cursor_enter(state);
    }

    /// The first form entered, with the state, if still to be.
    fn enter_pending(&mut self, state: &mut A) {
        if self.start {
            self.enter_form(0, 0, state);
        }
    }

    fn leave_form(&mut self, state: &mut A) {
        if self.form.is_none() {
            return;
        }
        self.dirty_all();
        if let Some(i) = self.focus {
            self.send(i, Msg::CursorLeave, state);
        }
        self.focus = None;
        for i in 0..self.items().len() {
            self.send(i, Msg::FormEnd, state);
        }
        self.form = None;
    }

    /// The focus to the next field, or the next row of a scroll group.
    /// mui skips the lines of a list past its end (255); the menu enters no
    /// row past the end of a group: nothing to skip.
    fn next_field(&mut self, state: &mut A) {
        if let Some(i) = self.focus {
            if self.send(i, Msg::EventNext, state) {
                return;
            }
            self.send(i, Msg::CursorLeave, state);
            // the next row of a scroll group, scrolled to it; past the last
            // row the group stays where it is, the way back up the same rows
            // (the top again entering the form, or entering the group from
            // above)
            let item = self.items()[i];
            if let Item::Scroll { visible, .. } = item
                && self.row + 1 < Self::row_count(&item, state)
            {
                self.row += 1;
                if self.row >= self.top + visible as u16 {
                    self.top += 1;
                }
                self.cursor_enter(state);
                return;
            }
        }
        let items = self.items();
        self.focus = match self.focus {
            Some(f) => items[f + 1..].iter().position(|i| i.selectable()).map(|k| f + 1 + k),
            None => None,
        }
        .or_else(|| self.first_selectable());
        if let Some(i) = self.focus {
            self.focus_on(i, false, state);
        }
        self.cursor_enter(state);
    }

    /// The focus to the field before, or the row before of a scroll group.
    fn prev_field(&mut self, state: &mut A) {
        if let Some(i) = self.focus {
            if self.send(i, Msg::EventPrev, state) {
                return;
            }
            self.send(i, Msg::CursorLeave, state);
            // the row before of a scroll group, scrolled to it
            if let Item::Scroll { .. } = self.items()[i]
                && self.row > 0
            {
                self.row -= 1;
                if self.row < self.top {
                    self.top = self.row;
                }
                self.cursor_enter(state);
                return;
            }
        }
        let items = self.items();
        self.focus = match self.focus {
            Some(f) => items[..f].iter().rposition(|i| i.selectable()),
            None => None,
        }
        .or_else(|| items.iter().rposition(|i| i.selectable()));
        if let Some(i) = self.focus {
            self.focus_on(i, true, state);
        }
        self.cursor_enter(state);
    }

    fn save_form_with_position(&mut self, pos: u16) {
        let Some(f) = self.form else { return };
        if self.stack_pos < STACK as i8 - 1 {
            self.stack_pos += 1;
        } else {
            // a loop, not copy_within(): that would pull in memmove, 1.3 KB
            for k in 0..STACK - 1 {
                self.stack[k] = self.stack[k + 1];
            }
        }
        self.stack[self.stack_pos as usize] = (f, pos);
    }

    /// the form gone from; with none, Home (mui does nothing): Back always
    /// leads somewhere, also after set_ui() and goto()
    fn restore_form(&mut self, state: &mut A) {
        if self.stack_pos < 0 {
            return self.home(state);
        }
        let (f, pos) = self.stack[self.stack_pos as usize];
        self.stack_pos -= 1;
        self.enter_form(f, pos, state);
    }

    /// the first form, the forms gone from forgotten
    fn home(&mut self, state: &mut A) {
        self.stack_pos = -1;
        self.enter_form(0, 0, state);
    }

    /// the cursor of the form kept, for goto_auto()
    fn save_cursor(&mut self, pos: u16) {
        let Some(f) = self.form else { return };
        match self.cache_form.iter().position(|&c| c == Some(f)) {
            Some(i) => self.cache_last = i,
            None => self.cache_last = (self.cache_last + 1) % CACHE,
        }
        self.cache_form[self.cache_last] = Some(f);
        self.cache_pos[self.cache_last] = pos;
    }

    /// a form with the cursor kept for it (mui_GotoFormAutoCursorPosition:
    /// the first two places of the cache)
    fn goto_auto(&mut self, f: usize, state: &mut A) {
        let mut pos = 0;
        for k in 0..2 {
            if self.cache_form[k] == Some(f) {
                pos = self.cache_pos[k];
            }
        }
        self.enter_form(f, pos, state);
    }

    /// A choice through a screen of its own: this form kept, and the page
    /// of the choice, the cursor on the entry chosen. A list: the focus on
    /// the list group of the page, at the entry shown (the first for a
    /// stale or an empty list), the view scrolled to it, at once (no
    /// next_field() per entry: a list may be long). The state is left.
    fn choose(&mut self, page: A::Page, chosen: u16, list: bool, state: &mut A) {
        if let Some(f) = self.find_form(page) {
            let pos = self.cursor_position(state);
            self.save_form_with_position(pos);
            self.enter_form(f, if list { 0 } else { chosen }, state);
            if list {
                for (i, item) in self.items().iter().enumerate() {
                    if let Item::Scroll { visible, rows: Rows::List(id), .. } = *item {
                        let row = list_index(chosen, state.list_len(id)).unwrap_or(0);
                        self.focus = Some(i);
                        self.row = row;
                        self.top = (row + 1).saturating_sub(visible as u16);
                    }
                }
            }
        }
    }

    /*=== the fields, as mui_u8g2.c ===*/

    /// The value of a field the menu changes, as a number to compare.
    fn value(item: &Item<A>, state: &mut A) -> Option<(Field<A>, u16)> {
        Some(match *item {
            Item::Check { id, .. } => (Field::Flag(id), *state.flag(id) as u16),
            Item::Radio { id, .. } | Item::Option { id, .. } => (Field::Sel(id), *state.sel(id) as u16),
            Item::Number { id, .. } | Item::Char { id, .. } | Item::Bar { id, .. } => (Field::Num(id), *state.num(id) as u16),
            Item::ListLine { id, .. } => (Field::List(id), *state.list_sel(id)),
            _ => return None,
        })
    }

    /// If the value of item, before, is no longer the same: App::changed(),
    /// and the rows of every field of the form that shows its variable (two
    /// fields of one variable, the other radio buttons of a choice).
    fn notify(&mut self, item: &Item<A>, before: Option<(Field<A>, u16)>, state: &mut A) {
        if let Some((field, v)) = before
            && Self::value(item, state).map(|(_, now)| now) != Some(v)
        {
            state.changed(field);
            if let Some(var) = Self::variable(item, state) {
                self.dirty_variable(var, state);
            }
        }
    }

    /// A message to item i; the answer of the field: handled (next, prev,
    /// in the edit mode). App::changed() for a value changed.
    fn send(&mut self, i: usize, msg: Msg, state: &mut A) -> bool {
        let item = self.target(i);
        let before = Self::value(&item, state);
        let answer = self.send_field(i, msg, state);
        self.notify(&item, before, state);
        answer
    }

    /// A select may change the form (a goto, a choice, back, an exit): then
    /// it returns at once, nothing of the old form used after it; send()
    /// notifies with its copy of the item, which has no value. Entering or
    /// leaving a form redraws the whole screen: the redraw of update() need
    /// not know the form changed. Other messages keep the form.
    fn send_field(&mut self, i: usize, msg: Msg, state: &mut A) -> bool {
        let item = self.target(i);
        let select = matches!(msg, Msg::CursorSelect | Msg::ValueIncrement | Msg::ValueDecrement);
        // the rows of a choice or a list: select sets the choice, and back.
        // An empty list takes the focus on its first row, as mui's first
        // line (mui_u8g2.c, arg 0 never skips): a form of the list alone
        // has a field to rest on, and select goes back
        if let Item::Scroll { rows: rows @ (Rows::Choice { .. } | Rows::List(_)), .. } = item {
            if select {
                // the value changed before the form gone back to is entered
                match rows {
                    Rows::Choice { id, .. } => {
                        let v = state.sel(id);
                        if *v != self.row as u8 {
                            *v = self.row as u8;
                            state.changed(Field::Sel(id));
                        }
                    }
                    // an empty list: back, nothing written; a row removed
                    // before the redraw: the list fitted, nothing chosen,
                    // the user selects again
                    Rows::List(id) => {
                        let n = state.list_len(id);
                        if self.row >= n && n > 0 {
                            self.fit_list(state);
                            return false;
                        }
                        let v = state.list_sel(id);
                        if self.row < n && *v != self.row {
                            *v = self.row;
                            state.changed(Field::List(id));
                        }
                    }
                    Rows::Items(_) => {}
                }
                self.restore_form(state);
            }
            return false;
        }
        // the fields that act
        match item {
            Item::Choose { id, page, .. } if select => {
                let v = *state.sel(id) as u16;
                self.choose(page, v, false, state);
                return false;
            }
            Item::ListChoose { id, page, .. } if select => {
                let v = *state.list_sel(id);
                self.choose(page, v, true, state);
                return false;
            }
            Item::Button { action, .. } if select => {
                match action {
                    Action::Goto(page) => {
                        if let Some(f) = self.find_form(page) {
                            let pos = self.cursor_position(state);
                            self.save_form_with_position(pos);
                            self.save_cursor(pos);
                            self.goto_auto(f, state);
                        }
                    }
                    Action::Back => {
                        self.restore_form(state);
                    }
                    Action::Exit(code) => {
                        let pos = self.cursor_position(state);
                        self.save_form_with_position(pos);
                        self.leave_form(state);
                        self.exit = Some(code);
                    }
                }
                return false;
            }
            Item::Check { id, .. } if select => {
                let v = state.flag(id);
                *v = !*v;
                return false;
            }
            Item::Radio { id, value, .. } if select => {
                // the other radio buttons of the choice: notify()
                *state.sel(id) = value;
                return false;
            }
            Item::Option { .. } | Item::ListLine { .. } | Item::Number { .. } | Item::Char { .. } | Item::Bar { .. } => {}
            _ => return false,
        }
        // a value: one step by the keys of the edit mode. UpDown: select
        // (up, down) enters and leaves the edit mode, where next and prev
        // step it; Select: select and up step it up, down down
        match (A::EDIT, msg) {
            (Edit::UpDown, _) if select => self.is_mud = !self.is_mud,
            (Edit::UpDown, Msg::EventNext | Msg::EventPrev) if self.is_mud => {
                Self::step_once(&item, msg == Msg::EventNext, state);
                return true;
            }
            (Edit::Select, Msg::CursorSelect | Msg::ValueIncrement) => Self::step_once(&item, true, state),
            (Edit::Select, Msg::ValueDecrement) => Self::step_once(&item, false, state),
            _ => {}
        }
        false
    }

    /// One step of a value up or down by the keys, in either edit mode,
    /// wrapping at its ends (a bar held there, unless it wraps), as
    /// mui_u8g2.c. Event::Step holds at the ends: step_values().
    fn step_once(item: &Item<A>, up: bool, state: &mut A) {
        match *item {
            Item::Option { id, options, .. } => {
                let (n, v) = (options.len() as u8, state.sel(id));
                *v = if up {
                    if *v >= n.saturating_sub(1) { 0 } else { *v + 1 }
                } else if *v == 0 {
                    n - 1
                } else {
                    *v - 1
                };
            }
            Item::ListLine { id, .. } => {
                // an empty list: nothing; past the list: from the first
                // entry, as shown; written only when the entry shown changes
                let n = state.list_len(id);
                let v = state.list_sel(id);
                let Some(i) = list_index(*v, n) else { return };
                let j = if up {
                    if i + 1 >= n { 0 } else { i + 1 }
                } else if i == 0 {
                    n - 1
                } else {
                    i - 1
                };
                if j != i {
                    *v = j;
                }
            }
            Item::Number { id, min, max, format, .. } => {
                let v = state.num(id);
                // the byte as the format reads it, and back
                let get = |b: u8| if format == Format::Signed { b as i8 as i16 } else { b as i16 };
                let x = get(*v);
                let x = if up {
                    let y = get((x + 1) as u8);
                    if y > max { min } else { y }
                } else if x > min {
                    x - 1
                } else {
                    max
                };
                *v = x as u8;
            }
            Item::Char { id, .. } => {
                // space, 0-9, A-Z, a-z, by their codes, round
                let v = state.num(id);
                loop {
                    *v = if up { v.wrapping_add(1) } else { v.wrapping_sub(1) };
                    if *v == b' ' || v.is_ascii_alphanumeric() {
                        break;
                    }
                }
            }
            Item::Bar { id, min, max, step, wrap, .. } => {
                // a grid step from the value shown
                let v = state.num(id);
                *v = bar_value(*v, min, max, step, if up { 1 } else { -1 }, wrap);
            }
            _ => {}
        }
    }

    /*=== touch ===*/

    /// The field a tap at (x, y) goes to: of the selectable items and the
    /// visible rows of scroll groups, the one whose bar is nearest in y,
    /// then nearest in x; none beyond half a row pitch (the title and the
    /// status row take no tap; the rows touch). A tap on a label goes
    /// to the field on its line, the nearest there. (item, scroll row,
    /// left and right of its reach)
    fn tap_target(&self, x: i32, y: i32, state: &mut A) -> Option<(usize, u16, i32, i32)> {
        let f = self.ui.font;
        let (a, d) = (f.ascent(), f.descent());
        let sw = self.screen.width_px as i32;
        let pitch = self.pitch();
        // (distance in y, distance in x, item, row, left, right)
        let mut best: Option<(i32, i32, usize, u16, i32, i32)> = None;
        let mut consider = |by: i32, (l, r): (i32, i32), i: usize, row: u16| {
            let (t, h) = bar_rows(by, a, d);
            let b = t + h;
            let dy = if y < t {
                t - y
            } else if y >= b {
                y - b + 1
            } else {
                0
            };
            let dx = if x < l {
                l - x
            } else if x >= r {
                x - r + 1
            } else {
                0
            };
            if dy <= pitch as i32 / 2 && best.is_none_or(|c| (dy, dx) < (c.0, c.1)) {
                best = Some((dy, dx, i, row, l, r));
            }
        };
        for (i, item) in self.items().iter().enumerate() {
            if !item.selectable() && !matches!(item, Item::Scroll { rows: Rows::List(_), .. }) {
                continue;
            }
            if let Item::Scroll { x: gx, y: gy, visible, rows } = *item {
                // the rows shown: the group where it was left; of a list,
                // every slot, so that a tap on a row removed (or on a slot
                // below the list) never takes a row nearby: tap()
                let top = self.top;
                let end = match rows {
                    Rows::List(_) => top + visible as u16,
                    _ => Self::row_count(item, &mut *state).min(top + visible as u16),
                };
                for k in top..end {
                    let ry = gy + (k - top) * pitch;
                    let reach = match rows {
                        Rows::Items(r) => crate::check::extent(&r[k as usize].with_y(ry), &f, &self.ui.icons, sw),
                        // a radio row: the box and its text
                        _ => (gx as i32, sw),
                    };
                    consider(ry as i32, reach, i, k);
                }
            } else {
                consider(item.y() as i32, crate::check::extent(item, &f, &self.ui.icons, sw), i, 0);
            }
        }
        best.map(|(_, _, i, row, l, r)| (i, row, l, r))
    }

    /// A value one step up or down, as a key in either edit mode does it.
    fn step(&mut self, i: usize, up: bool, state: &mut A) {
        match A::EDIT {
            Edit::Select => {
                self.send(i, if up { Msg::ValueIncrement } else { Msg::ValueDecrement }, state);
            }
            Edit::UpDown => {
                let mud = self.is_mud;
                self.is_mud = true;
                self.send(i, if up { Msg::EventNext } else { Msg::EventPrev }, state);
                self.is_mud = mud;
            }
        }
    }

    /// The focus on the last position (down) or the first (up), rows of a
    /// scroll group counted: Event::Move stops there.
    fn at_end(&self, down: bool, state: &mut A) -> bool {
        let Some(f) = self.focus else { return true };
        let items = self.items();
        let item = items[f];
        if let Item::Scroll { .. } = item {
            if down && self.row + 1 < Self::row_count(&item, state) {
                return false;
            }
            if !down && self.row > 0 {
                return false;
            }
        }
        if down { !items[f + 1..].iter().any(|i| i.selectable()) } else { !items[..f].iter().any(|i| i.selectable()) }
    }

    /// Event::Step: size steps of the focused value, held at its ends,
    /// never wrapping.
    fn step_by(&mut self, i: usize, up: bool, size: u8, state: &mut A) {
        let item = self.target(i);
        let before = Self::value(&item, state);
        self.step_values(i, up, size, state);
        self.notify(&item, before, state);
    }

    fn step_values(&mut self, i: usize, up: bool, size: u8, state: &mut A) {
        let n = size as i32;
        let toward = |v: i32, lo: i32, hi: i32| (if up { v + n } else { v - n }).clamp(lo, hi);
        match self.target(i) {
            Item::Number { id, min, max, format, .. } => {
                let v = state.num(id);
                let x = if format == Format::Signed { *v as i8 as i32 } else { *v as i32 };
                *v = toward(x, min as i32, max as i32) as u8;
            }
            Item::Bar { id, min, max, step, .. } if size != 0 => {
                // size grid steps from the value shown, held at the ends
                let v = state.num(id);
                let s = size as i16;
                *v = bar_value(*v, min, max, step, if up { s } else { -s }, false);
            }
            Item::Option { id, options, .. } => {
                let v = state.sel(id);
                *v = toward(*v as i32, 0, options.len() as i32 - 1).max(0) as u8;
            }
            Item::ListLine { id, .. } => {
                // as step_once(): an empty list, nothing; from the entry
                // shown, written only when it changes
                let n = state.list_len(id);
                let v = state.list_sel(id);
                if let Some(i) = list_index(*v, n) {
                    let j = toward(i as i32, 0, n as i32 - 1) as u16;
                    if j != i {
                        *v = j;
                    }
                }
            }
            Item::Char { id, .. } => {
                // space, 0-9, A-Z, a-z, ordered by their codes; held at
                // space and at z
                let valid = |c: u8| c == b' ' || c.is_ascii_alphanumeric();
                let v = state.num(id);
                for _ in 0..size {
                    let mut c = *v;
                    let next = loop {
                        if (up && c >= b'z') || (!up && c <= b' ') {
                            break None;
                        }
                        c = if up { c + 1 } else { c - 1 };
                        if valid(c) {
                            break Some(c);
                        }
                    };
                    match next {
                        Some(c) => *v = c,
                        None => break,
                    }
                }
            }
            _ => {}
        }
    }

    /// A tap: the nearest field takes the focus. A button acts, a checkbox
    /// toggles, a radio button or a row of a choice chooses, a choice opens
    /// its screen, at once. A field with a value (an option line, a list
    /// line, a number, a character, a bar) is only selected by the first
    /// tap; a tap on its line once selected steps its value: down on the
    /// left half of the screen, up on the right half. An edit mode ends.
    /// A tap on a slot of a list past its end (a row removed, not yet
    /// redrawn): the list fitted, nothing chosen, the focus where it was.
    fn tap(&mut self, x: i32, y: i32, state: &mut A) {
        self.is_mud = false;
        let Some((i, row, _, _)) = self.tap_target(x, y, state) else { return };
        if let Item::Scroll { rows: Rows::List(id), .. } = self.items()[i]
            && row >= state.list_len(id)
        {
            return self.fit_list(state);
        }
        let selected = self.focus == Some(i) && (!matches!(self.items()[i], Item::Scroll { .. }) || self.row == row);
        if self.focus != Some(i) {
            if let Some(old) = self.focus {
                self.send(old, Msg::CursorLeave, state);
            }
            self.focus = Some(i);
            self.send(i, Msg::CursorEnter, state);
        }
        if let Item::Scroll { .. } = self.items()[i] {
            self.row = row;
        }
        match self.target(i) {
            Item::Option { .. } | Item::ListLine { .. } | Item::Number { .. } | Item::Char { .. } | Item::Bar { .. } => {
                if selected {
                    self.step(i, x >= self.screen.width_px as i32 / 2, state);
                }
            }
            _ => {
                self.send(i, Msg::CursorSelect, state);
            }
        }
    }

    /*=== drawing ===*/

    fn draw(&mut self, state: &mut A) -> Result<(), B::Error> {
        let (first_tile_row, last_tile_row) = (self.lo_tile_row, self.hi_tile_row);
        if first_tile_row > last_tile_row {
            return Ok(());
        }
        self.clean();
        let r = self
            .passes(state, first_tile_row, last_tile_row, &mut |m, buf_tile_row, page_tile_row, end_tile_row| {
                m.send_rows(buf_tile_row, page_tile_row, end_tile_row)
            })
            .and_then(|()| self.display.bus.flush());
        if r.is_err() {
            // the display unknown after an error, a window command lost
            // perhaps: the next update sends the whole screen
            self.dirty_all();
        }
        r
    }

    /// The screen printed: as braille, or as a PNM bitmap; drawn again a
    /// pass at a time, with any buffer, into the printer in place of the
    /// display. The display is not touched. With the feature view or image.
    #[cfg(any(feature = "view", feature = "image"))]
    pub fn print(&mut self, how: Print, state: &mut A, out: &mut dyn Write) -> core::fmt::Result {
        self.enter_pending(state);
        let s = self.screen;
        #[cfg(feature = "image")]
        if how == Print::Pnm {
            print::pnm_header(s, F::MAXVAL, out)?;
        }
        #[cfg(feature = "view")]
        let stride = s.stride_bytes();
        self.passes(state, 0, s.tile_rows() - 1, &mut |m, buf_tile_row, page_tile_row, end_tile_row| match how {
            #[cfg(feature = "view")]
            Print::Braille => {
                let at = (page_tile_row - buf_tile_row) as usize * 8 * stride;
                print::braille(
                    &m.mem.bitmap[at..],
                    m.mem.map,
                    s,
                    page_tile_row - buf_tile_row,
                    (end_tile_row - page_tile_row) as usize * 8,
                    out,
                )
            }
            #[cfg(feature = "image")]
            Print::Pnm => print::pnm_rows::<F>(m.mem.bitmap, m.mem.map, m.clut, s, buf_tile_row, page_tile_row, end_tile_row, out),
        })?;
        #[cfg(feature = "image")]
        if how == Print::Pnm {
            out.write_str(print::PNM_END)?;
            out.write_char('\n')?;
        }
        self.report(state, out)?;
        // the tile map and the buffer now hold the printed screen: the
        // next update draws the whole screen
        self.dirty_all();
        Ok(())
    }

    /// After the picture: each field shown whose value it cannot show, by
    /// its line; a row of a scroll group if shown.
    #[cfg(any(feature = "view", feature = "image"))]
    fn report(&self, state: &mut A, out: &mut dyn Write) -> core::fmt::Result {
        for item in self.items() {
            if let Item::Scroll { y, visible, rows: Rows::Items(r), .. } = *item {
                for k in self.top..(self.top + visible as u16).min(r.len() as u16) {
                    if out_of_range(&r[k as usize], state) {
                        out_of_range_at(y + (k - self.top) * self.pitch(), out)?;
                    }
                }
            } else if out_of_range(item, state) {
                out_of_range_at(item.y(), out)?;
            }
        }
        Ok(())
    }

    /// Tile rows first_tile_row ..= last_tile_row drawn a pass at a time; after each pass, sink
    /// with the tile row at the start of the bitmap and the rows of the
    /// pass.
    fn passes<E>(&mut self, state: &mut A, first_tile_row: u16, last_tile_row: u16, sink: &mut Sink<'_, Self, E>) -> Result<(), E> {
        let s = self.screen;
        let bitmap_tile_rows = (self.mem.bitmap.len() / (8 * s.stride_bytes())) as u16;
        let full = bitmap_tile_rows >= s.tile_rows();
        // ping-pong: each tile row of the bitmap a half, passes of one tile
        // row in turn in half 0 and half 1
        let ping_pong = self.ping_pong();
        let mut half = 0;
        let items = self.items();
        let status = self.ui.status;
        let pitch = self.pitch();
        let (a, d) = (self.ui.font.ascent(), self.ui.font.descent());
        let line = self.ui.line_tile_rows;
        let mut page_tile_row = first_tile_row;
        while page_tile_row <= last_tile_row {
            let buf_tile_row = if full {
                0
            } else if ping_pong {
                page_tile_row - half
            } else {
                page_tile_row
            };
            let end_tile_row = if ping_pong { page_tile_row + 1 } else { (buf_tile_row + bitmap_tile_rows).min(last_tile_row + 1) };
            {
                let mut c = Canvas::new(self.mem.bitmap, s, buf_tile_row, page_tile_row, end_tile_row);
                c.clear_pass();
                reset_map(self.mem.map, &c);
                let ctx = Ctx {
                    font: self.ui.font,
                    icons: self.ui.icons,
                    focus: self.focus,
                    is_mud: self.is_mud,
                    row: self.row,
                    top: self.top,
                    pitch,
                };
                for item in status {
                    if in_pass(s, item, a, d, line, pitch, page_tile_row, end_tile_row) {
                        draw_item(&mut c, self.mem.map, &ctx, item, false, state);
                    }
                }
                for (k, item) in items.iter().enumerate() {
                    if in_pass(s, item, a, d, line, pitch, page_tile_row, end_tile_row) {
                        draw_item(&mut c, self.mem.map, &ctx, item, ctx.focus == Some(k), state);
                    }
                }
            }
            sink(self, buf_tile_row, page_tile_row, end_tile_row)?;
            page_tile_row = end_tile_row;
            half ^= 1;
        }
        Ok(())
    }

    /// Tile rows page_tile_row .. end_tile_row - 1 of the bitmap, which
    /// starts at tile row buf_tile_row, to the display: a request of their
    /// rows of the bitmap, the tile map from the entry of their first tile,
    /// the clut (Request).
    fn send_rows(&mut self, buf_tile_row: u16, page_tile_row: u16, end_tile_row: u16) -> Result<(), B::Error> {
        let s = self.screen;
        let stride = s.stride_bytes();
        let start = (page_tile_row - buf_tile_row) as usize * 8 * stride;
        let height = (end_tile_row - page_tile_row) * 8;
        let first_tile = (page_tile_row - buf_tile_row) as usize * s.tile_cols() as usize;
        let r = Request {
            bitmap: &self.mem.bitmap[start..start + height as usize * stride],
            map: &self.mem.map[first_tile / 2..],
            nibble: (first_tile & 1) as u8,
            clut: self.clut,
            stride: stride as u16,
            width: s.width_px,
            height,
        };
        let ping_pong = self.ping_pong();
        self.display.send_pass(&r, page_tile_row * 8, ping_pong)
    }
}

/// The entry of a list of n shown and stepped from: the saved selection
/// sel, the first entry past the list (a stale selection, left in the
/// state); none for an empty list.
fn list_index(sel: u16, n: u16) -> Option<u16> {
    (n > 0).then_some(if sel < n { sel } else { 0 })
}

/// A bar's value on its grid min, min + step, ..= max (max on the grid:
/// check()): the grid value nearest v, ties down, v outside the range at
/// the nearer end; then steps grid steps from it, past an end to the
/// other with wrap (keys and taps: one step), else held there. In i16: no
/// wrap at the byte. The drawing: 0 steps.
fn bar_value(v: u8, min: u8, max: u8, step: u8, steps: i16, wrap: bool) -> u8 {
    let step = step as i16;
    let last = (max - min) as i16 / step;
    let k = ((v.clamp(min, max) - min) as i16 + (step - 1) / 2) / step + steps;
    let k = if k < 0 {
        if wrap { last } else { 0 }
    } else if k > last {
        if wrap { 0 } else { last }
    } else {
        k
    };
    (min as i16 + k * step) as u8
}

/// A value of the state a field cannot show: the drawing shows it clamped
/// (a bar: at the nearest grid value) and leaves the state; print() names
/// the field. An empty list has no
/// entry to be out of.
#[cfg(any(feature = "view", feature = "image"))]
fn out_of_range<A: App>(item: &Item<A>, state: &mut A) -> bool {
    match *item {
        Item::Option { id, options, .. } | Item::Choose { id, options, .. } | Item::Scroll { rows: Rows::Choice { id, options }, .. } => {
            *state.sel(id) as usize >= options.len()
        }
        Item::ListLine { id, .. } | Item::ListChoose { id, .. } | Item::Scroll { rows: Rows::List(id), .. } => {
            let n = state.list_len(id);
            n > 0 && *state.list_sel(id) >= n
        }
        Item::Number { id, min, max, format, .. } => {
            let v = *state.num(id);
            let x = if format == Format::Signed { v as i8 as i16 } else { v as i16 };
            x < min || x > max
        }
        Item::Char { id, .. } => {
            let v = *state.num(id);
            !(v == b' ' || v.is_ascii_alphanumeric())
        }
        Item::Bar { id, min, max, step, .. } => {
            // below min, above max, or off the grid
            let v = *state.num(id);
            bar_value(v, min, max, step, 0, false) != v
        }
        _ => false,
    }
}

/// A variable of the state a field shows, by its kind and its address:
/// compared, never read through.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Var {
    Flag(*const bool),
    Num(*const u8),
    Sel(*const u8),
    List(*const u16),
}

struct Ctx {
    font: Font,
    icons: Font,
    focus: Option<usize>,
    is_mud: bool,
    row: u16,
    top: u16,
    pitch: u16,
}

/// the flags of the pi style: the focus, and editing
fn pi_flags(focus: bool, is_mud: bool) -> u8 {
    match (focus, is_mud) {
        (true, true) => BTN_INV | BTN_XFRAME,
        (true, false) => BTN_INV,
        _ => 0,
    }
}

/// The bar of a field, as u8g2_DrawButtonFrame() of mui_2bpp: a colour of
/// its tiles, by the flags: the focus, the edit, a button. Where the
/// layout has it.
fn bar(c: &mut Canvas, map: &mut [u8], font: Font, l: &Layout, y: i32, flags: u8) {
    let Some((x, w, ph)) = l.bar else { return };
    let role = if flags & BTN_INV != 0 {
        if flags & BTN_XFRAME != 0 { roles::EDIT } else { roles::INVERTED }
    } else if flags & 7 != 0 {
        roles::BUTTON
    } else {
        return;
    };
    let (top, h) = bar_rows(y, font.ascent(), font.descent());
    mark_bar(map, c, x - ph, top, w + 2 * ph, h, role);
}

/// A text of the forms, as a writer.
fn written(text: &str) -> impl FnMut(&mut dyn Write) + '_ {
    move |w| {
        let _ = w.write_str(text);
    }
}

/// A field: its text, written by write at the pen of the layout, and its
/// bar, as wide as the text. tw: the width of the text, when its place
/// depends on it (a centred button, a text at the right of its field); 0
/// when not.
#[allow(clippy::too_many_arguments)]
fn field<A: App>(c: &mut Canvas, map: &mut [u8], font: Font, item: &Item<A>, y: i32, flags: u8, tw: i32, write: &mut Text) {
    let sw = c.screen().width_px as i32;
    let x = layout::layout(item, &font, sw, tw).text_x;
    let (w, _) = draw_written(c, font, x, y, write);
    bar(c, map, font, &layout::layout(item, &font, sw, w), y, flags);
}

/// A checkbox or a radio button: the glyph of the controls font in a box
/// of the ascent, its text after a gap, and its bar.
#[allow(clippy::too_many_arguments)]
fn control(c: &mut Canvas, map: &mut [u8], font: Font, x: i32, y: i32, cp: u32, focus: bool, write: &mut Text) {
    c.draw_control(fonts::CONTROLS, x, y, font.ascent(), cp);
    let tx = layout::control(x, 0, &font).text_x;
    let (w, _) = draw_written(c, font, tx, y, write);
    bar(c, map, font, &layout::control(x, w, &font), y, if focus { BTN_INV } else { 0 });
}

fn draw_item<A: App>(c: &mut Canvas, map: &mut [u8], ctx: &Ctx, item: &Item<A>, focus: bool, state: &mut A) {
    let font = ctx.font;
    let sw = c.screen().width_px as i32;
    let y = item.y() as i32;
    let flags = pi_flags(focus, ctx.is_mud);
    match *item {
        Item::Label { x, text, .. } => {
            c.draw_text(font, x as i32, y, text);
        }
        Item::Text { x, label, id, .. } => {
            // the value after the label and a space; the label only with a
            // value
            let x = x as i32;
            let mut m = Pen::measure(font);
            if !label.is_empty() {
                let _ = m.write_str(label);
                let _ = m.write_str(" ");
            }
            let vx = x + m.run.pen;
            let (_, any) = draw_written(c, font, vx, y, &mut |w| state.text(id, w));
            if any {
                c.draw_text(font, x, y, label);
            }
        }
        Item::Icon { x, id, icons, .. } => {
            let n = state.level(id) as usize;
            if let Some(ch) = icons.chars().nth(n) {
                let mut b = [0u8; 4];
                c.draw_text(ctx.icons, x as i32, y, ch.encode_utf8(&mut b));
            }
        }
        Item::Button { text, width, .. } => {
            // a button of the width of its text: its bar always shows
            let flags = if width == Width::Min { BTN_BW1 | flags } else { flags };
            field(c, map, font, item, y, flags, font.text_width(text), &mut written(text));
        }
        Item::Check { x, id, text, .. } => {
            let cp = if *state.flag(id) { fonts::CHECKBOX_ON } else { fonts::CHECKBOX_OFF };
            control(c, map, font, x as i32, y, cp, focus, &mut written(text));
        }
        Item::Radio { x, id, value, text, .. } => {
            let cp = if *state.sel(id) == value { fonts::RADIO_ON } else { fonts::RADIO_OFF };
            control(c, map, font, x as i32, y, cp, focus, &mut written(text));
        }
        Item::Option { id, options, .. } | Item::Choose { id, options, .. } => {
            // past the options: the first shown, the state left
            let v = *state.sel(id) as usize;
            let text = options.get(v).or(options.first()).copied().unwrap_or("");
            field(c, map, font, item, y, flags, font.text_width(text), &mut written(text));
        }
        Item::Scroll { x, y, visible, rows } => {
            let n = match rows {
                Rows::Items(r) => r.len(),
                Rows::Choice { options, .. } => options.len(),
                Rows::List(id) => state.list_len(id) as usize,
            };
            let end = (ctx.top as usize + visible as usize).min(n);
            // no row in view (an empty list; a list shrunk, not yet
            // fitted): nothing, no mark
            if end <= ctx.top as usize {
                return;
            }
            for k in ctx.top as usize..end {
                let ry = y + (k as u16 - ctx.top) * ctx.pitch;
                let f = focus && ctx.row as usize == k;
                match rows {
                    Rows::Items(r) => draw_item(c, map, ctx, &r[k].with_y(ry), f, state),
                    Rows::Choice { id, options } => {
                        let cp = if *state.sel(id) as usize == k { fonts::RADIO_ON } else { fonts::RADIO_OFF };
                        control(c, map, font, x as i32, ry as i32, cp, f, &mut written(options[k]));
                    }
                    Rows::List(id) => {
                        let cp = if *state.list_sel(id) as usize == k { fonts::RADIO_ON } else { fonts::RADIO_OFF };
                        control(c, map, font, x as i32, ry as i32, cp, f, &mut |w| state.list_text(id, k as u16, w));
                    }
                }
            }
            // the marks: more rows above, below
            let a = font.ascent();
            if ctx.top > 0 {
                c.draw_control(fonts::CONTROLS, sw - a - 4, y as i32, a, fonts::MORE_ABOVE);
            }
            if end < n {
                let last = y + (end as u16 - 1 - ctx.top) * ctx.pitch;
                c.draw_control(fonts::CONTROLS, sw - a - 4, last as i32, a, fonts::MORE_BELOW);
            }
        }
        Item::ListChoose { id, .. } | Item::ListLine { id, .. } => {
            // past the list: the first entry shown, the state left; an
            // empty list: a blank value, no list_text()
            let v = list_index(*state.list_sel(id), state.list_len(id));
            let mut text = |w: &mut dyn Write| {
                if let Some(i) = v {
                    state.list_text(id, i, w);
                }
            };
            // a list line: the text at the right of its field, its width first
            let tw = if let Item::ListLine { .. } = *item {
                let mut m = Pen::measure(font);
                text(&mut m);
                m.run.end
            } else {
                0
            };
            field(c, map, font, item, y, flags, tw, &mut text);
        }
        Item::Number { id, min, max, format, .. } => {
            // the digits of the widest value
            let cnt = layout::number_wide(min, max, format).len();
            // out of min ..= max: shown at the nearer end, the state left
            let v = *state.num(id);
            let (v, s) = match format {
                Format::Signed => {
                    let s = (v as i8 as i16).min(max).max(min);
                    (s as u8, s)
                }
                _ => ((v as i16).min(max).max(min) as u8, 0),
            };
            field(c, map, font, item, y, flags, 0, &mut |w| {
                let mut buf = [0; 10];
                let _ = match format {
                    Format::Unsigned => w.write_str(number(v as u32, Base::Dec, cnt, &mut buf)),
                    // the sign apart
                    Format::Signed => {
                        let _ = w.write_str(if s < 0 { "-" } else { "+" });
                        w.write_str(number(s.unsigned_abs() as u32, Base::Dec, cnt - 1, &mut buf))
                    }
                    Format::Hex => w.write_str(number(if cnt == 1 { v & 15 } else { v } as u32, Base::Hex, cnt, &mut buf)),
                };
            });
        }
        Item::Char { id, .. } => {
            // not a character of the field: the next one shown, the state left
            let mut v = *state.num(id);
            while !(v == b' ' || v.is_ascii_alphanumeric()) {
                v = v.wrapping_add(1);
            }
            let s = [v];
            let text = core::str::from_utf8(&s).unwrap_or(" ");
            field(c, map, font, item, y, flags, font.text_width(text), &mut written(text));
        }
        Item::Bar { id, min, max, step, value, .. } => {
            // the grid value nearest the state, the state left
            let v = bar_value(*state.num(id), min, max, step, 0, false);
            let l = layout::layout(item, &font, sw, 0);
            let (x, w) = l.track;
            let height = font.ascent() * 2 / 3;
            // the indicator: the value of max on the track, inside its edges
            let val = (v as i32 * (w - 2)).checked_div(max as i32).unwrap_or(0);
            // a slider as in LVGL: the track at code 1, the indicator at 3,
            // in tiles of the slider role
            mark_tiles(map, c, x, y - height, w, height, roles::SLIDER);
            for yy in y - height..y {
                for xx in x..x + w {
                    c.pixel_level(xx, yy, 1);
                }
            }
            c.draw_box(x, y - height, val + 2, height);
            if value {
                let cnt = layout::digits(max as i16).len();
                draw_written(c, font, l.text_x, y, &mut |w| {
                    let _ = w.write_str(number(v as u32, Base::Dec, cnt, &mut [0; 10]));
                });
            }
            bar(c, map, font, &l, y, flags);
        }
    }
}

/// The line of report() for a field at y that cannot show its value.
#[cfg(any(feature = "view", feature = "image"))]
fn out_of_range_at(y: u16, out: &mut dyn Write) -> core::fmt::Result {
    out.write_str("out of range at y ")?;
    out.write_str(number(y as u32, Base::Dec, 1, &mut [0; 10]))?;
    out.write_char('\n')
}

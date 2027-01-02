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

use crate::clut::{PixelFormat, Rgb444};
use crate::display::{Bus, Display};
use crate::layout::{self, bar_rows};
use crate::roles::tile_rows;
use crate::screen::{Screen, buffer_len, map_len};
use crate::ui::{Action, App, Dirty, Edit, Event, Field, Form, Item, Rows, Ui};
#[cfg(any(feature = "view", feature = "image"))]
use crate::ui::{Base, number};
#[cfg(any(feature = "view", feature = "image"))]
use core::fmt::Write;

/// The memory the application lends: the bitmap and the tile map, of the
/// same number of tile rows, one to all (screen::buffer_len, map_len). The
/// transmit buffers are the bus's. With the feature clut-dma a bitmap of
/// two tile rows is two halves in ping-pong (DESIGN.md, clut-dma). At 4 and
/// 8 bpp the bitmap a strip of H pixel rows (Menu::STRIP bytes), or two in
/// ping-pong with the feature clut-dma; the map empty.
pub struct Memory<'a> {
    pub bitmap: &'a mut [u8],
    pub map: &'a mut [u8],
}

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
    // a picture: the tile rows of its region, y its top
    if let Item::Picture { y, h, .. } = *item {
        return if h == 0 || y >= s.height_px { None } else { Some((y / 8, ((y + h - 1) / 8).min(s.tile_rows() - 1))) };
    }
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

mod items;
mod strips;
mod tiles;

/// The messages to a field, of mui's those that act: a select and the
/// steps.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Msg {
    CursorSelect,
    ValueIncrement,
    ValueDecrement,
    EventNext,
    EventPrev,
}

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

/// The menu at BPP bits a pixel: 2, the tiles; 4 or 8, minimal-draw's
/// frame in strips of H pixel rows of a screen W pixels wide (W, H unused at 2).
pub struct Menu<'a, A: App, B, F: PixelFormat = Rgb444, const BPP: u32 = 2, const W: usize = 0, const H: usize = 0> {
    screen: &'static Screen,
    display: Display<B, F>,
    mem: Memory<'a>,
    ui: &'static Ui<A>,
    /// the dark theme, else the light
    dark: bool,
    /// the form shown, an index of ui.forms
    form: Option<usize>,
    /// the item with the focus, an index of the items of the form
    focus: Option<usize>,
    /// with the focus on a scroll group: the row
    row: u16,
    /// the first row shown of the scroll group of the form
    top: u16,
    is_mud: bool,
    /// the lowest and the highest pixel row to send, one block; none when
    /// lo is above hi; at 2 bpp rounded out to tile rows
    lo_dirty_row: u16,
    hi_dirty_row: u16,
    /// the forms gone from, each at its place: the form, the item with
    /// the focus, the row and the top row of the scroll group
    stack: [(u8, u16, u16, u16); STACK],
    stack_pos: i8,
    exit: Option<A::Exit>,
    /// the first form to enter, at the next update or print, where the
    /// state is: the start, another user interface
    start: bool,
}

impl<'a, A: App, B: Bus, F: PixelFormat, const BPP: u32, const W: usize, const H: usize> Menu<'a, A, B, F, BPP, W, H> {
    /// The bytes of a strip at 4 or 8 bpp, W x H pixels; 0 at 2 bpp.
    pub const STRIP: usize = match BPP {
        4 => minimal_draw::ink::Frame::<4, W, H>::LEN,
        8 => minimal_draw::ink::Frame::<8, W, H>::LEN,
        _ => 0,
    };

    /// The menu on the first form of ui, at the depth of its type:
    /// `Menu<'_, A, B, F>` 2 bpp, `Menu<'_, A, B, F, 8, 240, 16>` 8 bpp in
    /// strips of 16 pixel rows of a screen 240 wide; nothing drawn yet. The
    /// display is initialised (Display::init()).
    pub fn new(screen: &'static Screen, display: Display<B, F>, mem: Memory<'a>, ui: &'static Ui<A>) -> Self {
        let m = Menu {
            screen,
            display,
            mem,
            ui,
            dark: false,
            form: None,
            focus: None,
            row: 0,
            top: 0,
            is_mud: false,
            lo_dirty_row: u16::MAX,
            hi_dirty_row: 0,
            stack: [(0, 0, 0, 0); STACK],
            stack_pos: -1,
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
        if BPP != 2 {
            let n = self.mem.bitmap.len();
            assert!(W == s.width_px as usize, "minimal-ui: W is not the width of the screen");
            assert!(
                n == Self::STRIP || (cfg!(feature = "clut-dma") && n == 2 * Self::STRIP),
                "minimal-ui: the bitmap is not a strip (Menu::STRIP), or two with clut-dma"
            );
            return;
        }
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
        if BPP != 2 {
            return cfg!(feature = "clut-dma") && self.mem.bitmap.len() == 2 * Self::STRIP;
        }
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
                    self.dirty_rows(0, s * 8 - 1);
                }
            }
            Event::Light => {
                self.dark = false;
                self.dirty_all();
            }
            Event::Dark => {
                self.dark = true;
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

    /// What the application changed outside the menu, marked, on the form
    /// shown; sent by send(), or by the next update(). A variable: the rows
    /// of every field that shows it, as a key's change. A text: the rows of
    /// the text fields of that id. A picture: pixel rows first ..= last of
    /// the screen, clipped to the region of each picture of that id; the
    /// region's rows, the whole picture. At 2 bpp whole tile rows. A field
    /// or picture not shown, rows outside the regions, or first above last:
    /// nothing marked. Events need no dirty(): update() marks and sends.
    pub fn dirty(&mut self, what: Dirty<A>, state: &mut A) {
        match what {
            Dirty::Flag(id) => self.dirty_variable(Var::Flag(state.flag(id)), state),
            Dirty::Num(id) => self.dirty_variable(Var::Num(state.num(id)), state),
            Dirty::Sel(id) => self.dirty_variable(Var::Sel(state.sel(id)), state),
            Dirty::List(id) => self.dirty_variable(Var::List(state.list_sel(id)), state),
            Dirty::Txt(id) => self.dirty_text(id),
            Dirty::Picture(id, first, last) => self.dirty_picture(id, first, last),
        }
    }

    /// The rows marked by dirty() drawn and sent, one block; the menu's
    /// state untouched. Nothing marked, or no form shown: nothing sent.
    pub fn send(&mut self, state: &mut A) -> Result<(), B::Error> {
        if self.form.is_some() {
            self.draw(state)
        } else {
            self.clean();
            Ok(())
        }
    }

    /// The rows of the text fields of id on the form shown: a row of a
    /// scroll group of items if shown; the whole screen when rows are not
    /// known.
    fn dirty_text(&mut self, id: A::Txt) {
        let pitch = self.pitch();
        for item in self.items() {
            match *item {
                Item::Text { y, id: t, .. } => {
                    if t == id && !self.dirty_field(Some(y)) {
                        self.dirty_all();
                    }
                }
                Item::Scroll { y, visible, rows: Rows::Items(r), .. } => {
                    for k in self.top..(self.top + visible as u16).min(r.len() as u16) {
                        if let Item::Text { id: t, .. } = r[k as usize]
                            && t == id
                            && !self.dirty_field(Some(y + (k - self.top) * pitch))
                        {
                            self.dirty_all();
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// Pixel rows first ..= last of the screen, clipped to the region of
    /// each picture of id on the form shown.
    fn dirty_picture(&mut self, id: A::Picture, first: u16, last: u16) {
        let bottom = self.screen.height_px;
        for item in self.items() {
            if let Item::Picture { y, h, id: p, .. } = *item
                && p == id
                && h > 0
                && y < bottom
            {
                let lo = first.max(y);
                let hi = last.min(y + h - 1).min(bottom - 1);
                if lo <= hi {
                    self.dirty_rows(lo, hi);
                }
            }
        }
    }

    /*=== the pixel rows of an update ===*/

    /// The block widened by pixel rows first ..= last.
    fn dirty_rows(&mut self, first: u16, last: u16) {
        if first < self.lo_dirty_row {
            self.lo_dirty_row = first;
        }
        if last > self.hi_dirty_row {
            self.hi_dirty_row = last;
        }
    }

    /// The whole screen.
    fn dirty_all(&mut self) {
        self.dirty_rows(0, self.screen.height_px - 1);
    }

    /// Nothing to send.
    fn clean(&mut self) {
        self.lo_dirty_row = u16::MAX;
        self.hi_dirty_row = 0;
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
                self.dirty_rows(first_tile_row * 8, last_tile_row * 8 + 7);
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

    fn send_focus(&mut self, msg: Msg, state: &mut A) {
        if let Some(i) = self.focus {
            self.message(i, msg, state);
        }
    }

    /// A field takes the cursor: the edit mode ends.
    fn cursor_enter(&mut self) {
        self.is_mud = false;
    }

    fn enter_form(&mut self, form: usize, initial: u16, state: &mut A) {
        self.leave_form();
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
        self.focus = self.first_selectable();
        if let Some(i) = self.focus {
            self.focus_on(i, false, state);
        }
        for _ in 0..initial {
            self.next_field(state);
        }
        self.cursor_enter();
    }

    /// The first form entered, with the state, if still to be.
    fn enter_pending(&mut self, state: &mut A) {
        if self.start {
            self.enter_form(0, 0, state);
        }
    }

    fn leave_form(&mut self) {
        if self.form.is_none() {
            return;
        }
        self.dirty_all();
        self.focus = None;
        self.form = None;
    }

    /// The focus to the next field, or the next row of a scroll group.
    /// mui skips the lines of a list past its end (255); the menu enters no
    /// row past the end of a group: nothing to skip.
    fn next_field(&mut self, state: &mut A) {
        if let Some(i) = self.focus {
            if self.message(i, Msg::EventNext, state) {
                return;
            }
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
                self.cursor_enter();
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
        self.cursor_enter();
    }

    /// The focus to the field before, or the row before of a scroll group.
    fn prev_field(&mut self, state: &mut A) {
        if let Some(i) = self.focus {
            if self.message(i, Msg::EventPrev, state) {
                return;
            }
            // the row before of a scroll group, scrolled to it
            if let Item::Scroll { .. } = self.items()[i]
                && self.row > 0
            {
                self.row -= 1;
                if self.row < self.top {
                    self.top = self.row;
                }
                self.cursor_enter();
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
        self.cursor_enter();
    }

    /// The form shown kept on the Back stack, at its place.
    fn save_form(&mut self) {
        let Some(f) = self.form else { return };
        if self.stack_pos < STACK as i8 - 1 {
            self.stack_pos += 1;
        } else {
            // a loop, not copy_within(): that would pull in memmove, 1.3 KB
            for k in 0..STACK - 1 {
                self.stack[k] = self.stack[k + 1];
            }
        }
        self.stack[self.stack_pos as usize] = (f as u8, self.focus.unwrap_or(0) as u16, self.row, self.top);
    }

    /// the form gone from; with none, Home (mui does nothing): Back always
    /// leads somewhere, also after set_ui() and goto()
    fn restore_form(&mut self, state: &mut A) {
        if self.stack_pos < 0 {
            return self.home(state);
        }
        let place = self.stack[self.stack_pos as usize];
        self.stack_pos -= 1;
        self.enter_place(place, state);
    }

    /// A form at a place kept: the item with the focus, the row and the
    /// top row of its scroll group, as left; no next_field() replayed, a
    /// list may be long. A list that shrank: fitted, its row past the end
    /// the last (fit_list()).
    fn enter_place(&mut self, (f, item, row, top): (u8, u16, u16, u16), state: &mut A) {
        self.enter_form(f as usize, 0, state);
        if self.focus.is_some() {
            self.focus = Some(item as usize);
            self.row = row;
            self.top = top;
            self.fit_list(state);
        }
    }

    /// the first form, the forms gone from forgotten
    fn home(&mut self, state: &mut A) {
        self.stack_pos = -1;
        self.enter_form(0, 0, state);
    }

    /// A goto: the form at the place kept for it on the Back stack, the
    /// newest; else at its first field. Nothing is above the first form:
    /// the forms gone from forgotten.
    fn goto_form(&mut self, f: usize, state: &mut A) {
        let mut k = self.stack_pos;
        if f == 0 {
            self.stack_pos = -1;
        }
        while k >= 0 {
            let place = self.stack[k as usize];
            if place.0 as usize == f {
                return self.enter_place(place, state);
            }
            k -= 1;
        }
        self.enter_form(f, 0, state);
    }

    /// A choice through a screen of its own: this form kept, and the page
    /// of the choice, the cursor on the entry chosen. A list: the focus on
    /// the list group of the page, at the entry shown (the first for a
    /// stale or an empty list), the view scrolled to it, at once (no
    /// next_field() per entry: a list may be long). The state is left.
    fn choose(&mut self, page: A::Page, chosen: u16, list: bool, state: &mut A) {
        if let Some(f) = self.find_form(page) {
            self.save_form();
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
    fn message(&mut self, i: usize, msg: Msg, state: &mut A) -> bool {
        let item = self.target(i);
        let before = Self::value(&item, state);
        let answer = self.send_field(i, msg, state);
        self.notify(&item, before, state);
        answer
    }

    /// A select may change the form (a goto, a choice, back, an exit): then
    /// it returns at once, nothing of the old form used after it; message()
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
            Item::Choose { id, page, options, .. } if select => {
                // the screen at the option shown, the first past the options
                let v = *state.sel(id) as u16;
                let v = if (v as usize) < options.len() { v } else { 0 };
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
                            self.save_form();
                            self.goto_form(f, state);
                        }
                    }
                    Action::Back => {
                        self.restore_form(state);
                    }
                    Action::Exit(code) => {
                        self.save_form();
                        self.leave_form();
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
    /// wrapping at its ends (a bar or a number held there, unless it wraps). Event::Step holds at the ends: step_values().
    fn step_once(item: &Item<A>, up: bool, state: &mut A) {
        match *item {
            Item::Option { id, options, .. } => {
                // from the option shown, the first past the options; 256
                // options, n not a byte
                let n = options.len();
                let v = state.sel(id);
                let i = if (*v as usize) < n { *v as usize } else { 0 };
                let j = if up {
                    if i + 1 >= n { 0 } else { i + 1 }
                } else if i == 0 {
                    n - 1
                } else {
                    i - 1
                };
                *v = j as u8;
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
            Item::Number { id, min, max, step, wrap, .. } => {
                let v = state.num(id);
                *v = number_value(*v, min, max, step, if up { 1 } else { -1 }, wrap);
            }
            Item::Char { id, .. } => {
                // space, 0-9, A-Z, a-z, by their codes, round
                let v = state.num(id);
                let mut c = char_byte(*v);
                loop {
                    c = if up { c.wrapping_add(1) } else { c.wrapping_sub(1) };
                    if c == b' ' || c.is_ascii_alphanumeric() {
                        break;
                    }
                }
                *v = c as i16;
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
    /// then nearest in x; none beyond half a row pitch (the rows touch).
    /// The status row and the title take no tap: none above the content
    /// zone. A tap on a label goes to the field on its line, the nearest
    /// there. (item, scroll row, left and right of its reach)
    fn tap_target(&self, x: i32, y: i32, state: &mut A) -> Option<(usize, u16, i32, i32)> {
        if y < (self.screen.status_tile_rows as i32 + self.screen.title_tile_rows as i32) * 8 {
            return None;
        }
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
                self.message(i, if up { Msg::ValueIncrement } else { Msg::ValueDecrement }, state);
            }
            Edit::UpDown => {
                let mud = self.is_mud;
                self.is_mud = true;
                self.message(i, if up { Msg::EventNext } else { Msg::EventPrev }, state);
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
            Item::Number { id, min, max, step, .. } if size != 0 => {
                // size grid steps, held at the ends
                let v = state.num(id);
                *v = number_value(*v, min, max, step, if up { n } else { -n }, false);
            }
            Item::Bar { id, min, max, step, .. } if size != 0 => {
                // size grid steps from the value shown, held at the ends
                let v = state.num(id);
                *v = bar_value(*v, min, max, step, if up { n } else { -n }, false);
            }
            Item::Option { id, options, .. } => {
                // from the option shown, the first past the options
                let n = options.len() as i32;
                let v = state.sel(id);
                let i = if (*v as i32) < n { *v as i32 } else { 0 };
                *v = toward(i, 0, n - 1) as u8;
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
                    let mut c = char_byte(*v);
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
                        Some(c) => *v = c as i16,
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
        self.focus = Some(i);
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
                self.message(i, Msg::CursorSelect, state);
            }
        }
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
}

/// The entry of a list of n shown and stepped from: the saved selection
/// sel, the first entry past the list (a stale selection, left in the
/// state); none for an empty list.
fn list_index(sel: u16, n: u16) -> Option<u16> {
    (n > 0).then_some(if sel < n { sel } else { 0 })
}

/// A bar's value on its grid min, min + step, ..= max (max on the grid:
/// check()): the grid value nearest v, ties down, v outside the range at
/// the nearer end; then steps grid steps from it (grid()). The drawing: 0
/// steps.
fn bar_value(v: i16, min: i16, max: i16, step: u16, steps: i32, wrap: bool) -> i16 {
    let d = v.clamp(min, max) as i32 - min as i32;
    let step = step as i32;
    grid((d + (step - 1) / 2) / step + steps, min, max, step, wrap)
}

/// A number steps grid steps from v, on its grid min, min + step, ..= max
/// (max on the grid: check()): the first step up or down from a value off
/// the grid goes to the next grid value, v outside the range counts as the
/// nearer end (grid()).
fn number_value(v: i16, min: i16, max: i16, step: u16, steps: i32, wrap: bool) -> i16 {
    let d = v.clamp(min, max) as i32 - min as i32;
    let step = step as i32;
    // from below v upwards, from above v downwards
    let k = if steps < 0 { (d + step - 1) / step } else { d / step };
    grid(k + steps, min, max, step, wrap)
}

/// Grid value k, min + k * step: past an end the other with wrap (keys and
/// taps: one step), else held there. In i32: no overflow at the ends of
/// i16.
fn grid(k: i32, min: i16, max: i16, step: i32, wrap: bool) -> i16 {
    let last = (max as i32 - min as i32) / step;
    let k = if k < 0 {
        if wrap { last } else { 0 }
    } else if k > last {
        if wrap { 0 } else { last }
    } else {
        k
    };
    (min as i32 + k * step) as i16
}

/// The byte of a character field; a value that is no byte counts as 0.
fn char_byte(v: i16) -> u8 {
    u8::try_from(v).unwrap_or(0)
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
        Item::Number { id, min, max, .. } => {
            let v = *state.num(id);
            v < min || v > max
        }
        Item::Char { id, .. } => {
            let v = char_byte(*state.num(id));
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
    Num(*const i16),
    Sel(*const u8),
    List(*const u16),
}

/// The line of report() for a field at y that cannot show its value.
#[cfg(any(feature = "view", feature = "image"))]
fn out_of_range_at(y: u16, out: &mut dyn Write) -> core::fmt::Result {
    out.write_str("out of range at y ")?;
    out.write_str(number(y as u32, Base::Dec, 1, &mut [0; 10]))?;
    out.write_char('\n')
}

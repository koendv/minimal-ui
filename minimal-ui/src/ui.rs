// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The user interface: forms of items, typed constants in flash; the fields
//! take their values from the state of the application through the trait
//! App, by ids that are enums of the application, one per kind of value.

use crate::font::Font;
use minimal_draw::ink::Frame;

/// The base of number(): a type, so no other base can be given.
#[derive(Clone, Copy, PartialEq)]
pub enum Base {
    Dec = 10,
    /// A to F
    Hex = 16,
}

/// v in base, at least width digits, zeros in front; written from the end
/// of buf, as Arduino's printNumber. For the numbers of the menu, and of
/// App::text(), without core::fmt. A buffer of 10 holds every u32. A
/// slice: an array's length lets the compiler unroll the loop at
/// opt-level 3.
#[inline(never)]
pub fn number(mut v: u32, base: Base, width: usize, buf: &mut [u8]) -> &str {
    let base = base as u32;
    let mut i = buf.len();
    while i > 0 && (v != 0 || i == buf.len() || buf.len() - i < width) {
        let c = (v % base) as u8;
        v /= base;
        i -= 1;
        buf[i] = if c < 10 { b'0' + c } else { b'A' - 10 + c };
    }
    // SAFETY: base 10 or 16: only the ASCII digits 0 to 9 and A to F written
    unsafe { core::str::from_utf8_unchecked(&buf[i..]) }
}

/// The state of the application, lent to the menu at each call; its ids.
/// A kind of value the application does not use takes an empty enum, and
/// keeps the default method.
///
/// flag(), num(), sel(), list_sel(): the place of the value of an id, the
/// same place at each call. The menu knows the fields of one variable by
/// that place: a value it changes redraws every field of the form at the
/// same place. A value kept in two places (two copies, kept equal in
/// changed()), or a value the application changes itself, is not seen:
/// Event::Refresh draws the form again.
pub trait App: 'static {
    /// the forms: an enum without data, of at most 256 forms (a byte at most,
    /// check()), PartialEq derived
    type Page: Copy + PartialEq + 'static;
    /// checkboxes: a bool
    type Flag: Copy + 'static;
    /// numbers, bars and characters: an i16
    type Num: Copy + 'static;
    /// option lines and radio buttons: the index of the choice
    type Sel: Copy + 'static;
    /// read-only texts; PartialEq derived, for Menu::dirty()
    type Txt: Copy + PartialEq + 'static;
    /// icons: the index of the icon
    type Level: Copy + 'static;
    /// lists from the state: their length, texts and the choice
    type List: Copy + 'static;
    /// what an exit button returns
    type Exit: Copy + 'static;
    /// pictures, drawn by draw()
    type Picture: Copy + PartialEq + 'static;
    /// the colours: `crate::DefaultTheme`, or a theme of the application's
    /// own, the type of a file of tools/minimal-ui-theme
    type Theme: crate::Theme;

    /// how a value is edited, for the input device: at compile time
    const EDIT: Edit;

    fn flag(&mut self, _id: Self::Flag) -> &mut bool {
        unreachable!("minimal-ui: no flags")
    }
    fn num(&mut self, _id: Self::Num) -> &mut i16 {
        unreachable!("minimal-ui: no numbers")
    }
    fn sel(&mut self, _id: Self::Sel) -> &mut u8 {
        unreachable!("minimal-ui: no choices")
    }
    /// The text of a read-only text; nothing written draws nothing.
    fn text(&mut self, _id: Self::Txt, _out: &mut dyn core::fmt::Write) {}
    fn level(&mut self, _id: Self::Level) -> u8 {
        0
    }
    /// The number of entries of a list.
    fn list_len(&mut self, _id: Self::List) -> u16 {
        0
    }
    /// The text of entry i of a list.
    fn list_text(&mut self, _id: Self::List, _i: u16, _out: &mut dyn core::fmt::Write) {}
    /// The entry chosen of a list.
    fn list_sel(&mut self, _id: Self::List) -> &mut u16 {
        unreachable!("minimal-ui: no lists")
    }
    /// A form is entered, before it is drawn: by a button, back, home, the
    /// start, or the next key after an exit (mui's FORM_START, MUI_AUX).
    /// Values set here are drawn with the form.
    fn enter(&mut self, _page: Self::Page) {}
    /// A value was changed by the menu: each change, a key, a step or a tap;
    /// not a value the application changes itself.
    fn changed(&mut self, _field: Field<Self>) {}
    /// A picture drawn into a strip of D bpp, W pixels wide, H pixel rows
    /// (minimal-draw's frame), in screen coordinates; called for each strip
    /// that meets its region, after the items before it, before the items
    /// after it. Not clipped to the region. At 2 bpp not called.
    fn draw<const D: u32, const W: usize, const H: usize>(&mut self, _id: Self::Picture, _frame: &mut Frame<'_, D, W, H>) {}
}

/// The value the menu changed, for App::changed().
pub enum Field<A: App + ?Sized> {
    Flag(A::Flag),
    Num(A::Num),
    Sel(A::Sel),
    List(A::List),
}

impl<A: App + ?Sized> Clone for Field<A> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<A: App + ?Sized> Copy for Field<A> {}

/// What the application changed outside the menu, for Menu::dirty(): a
/// variable, found by its address, as a key's change; the texts of an id;
/// pixel rows first, last of the screen of the pictures of an id.
pub enum Dirty<A: App + ?Sized> {
    Flag(A::Flag),
    Num(A::Num),
    Sel(A::Sel),
    List(A::List),
    Txt(A::Txt),
    Picture(A::Picture, u16, u16),
}

impl<A: App + ?Sized> Clone for Dirty<A> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<A: App + ?Sized> Copy for Dirty<A> {}

/// The rows of a scroll group.
pub enum Rows<A: App> {
    /// items of any kind, which stay in the form when chosen
    Items(&'static [Item<A>]),
    /// the options of a choice, as radio rows: select sets the choice and
    /// goes back to the form before
    Choice { id: A::Sel, options: &'static [&'static str] },
    /// a list from the state, as radio rows: select sets the choice and
    /// goes back
    List(A::List),
}

/// How a value is edited (mui: mse, mud).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edit {
    /// select changes the value, or activates; up and down change it
    Select,
    /// select enters an edit mode, where next and prev change the value
    UpDown,
}

/// What a button does.
pub enum Action<A: App> {
    /// to a form, the form left kept for Back; to the first form, none kept
    Goto(A::Page),
    /// back to the form before; with none, the first form
    Back,
    /// leave the menu; update() returns the code
    Exit(A::Exit),
}

/// The width of a button, which decides its look: Min is a button, its bar
/// always in the button colour; Full is a line across the screen, its bar
/// with the focus only. mui's w2 (half the screen less 10 pixels) is not
/// kept: two such buttons in a row share the tile of their corners.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Width {
    /// as wide as the text, centred on x (mui: wm_fi)
    Min,
    /// across the screen, x from both edges (mui: w1_pi)
    Full,
}

/// How a number is written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    /// the digits of the value, a - below 0; at the right of the field
    Decimal,
    /// zeros in front, as many digits as min and max have; a sign, + or -,
    /// if min is below 0 (mui: u8, s8): the hours and minutes of a clock
    Padded,
    /// hexadecimal, from 0, one to four digits, as many as max has, zeros in
    /// front (mui: x8)
    Hex,
}

/// An item of a form. Coordinates in pixels; y is the baseline, but for a
/// picture.
// one line a variant: rustfmt splits every variant once one has a doc comment
#[rustfmt::skip]
pub enum Item<A: App> {
    Label { x: u16, y: u16, text: &'static str },
    /// read only: the label, a space, the text from the state; nothing when
    /// the text is empty
    Text { x: u16, y: u16, label: &'static str, id: A::Txt },
    /// an icon of the icon font: the n-th character of icons, n from the
    /// state
    Icon { x: u16, y: u16, id: A::Level, icons: &'static str },
    Button { x: u16, y: u16, text: &'static str, action: Action<A>, width: Width },
    Check { x: u16, y: u16, id: A::Flag, text: &'static str },
    /// a radio button: selected, the choice id takes value
    Radio { x: u16, y: u16, id: A::Sel, value: u8, text: &'static str },
    /// an option line: the choice is an index of options; the text at the
    /// right of width pixels
    Option { x: u16, y: u16, id: A::Sel, width: u16, options: &'static [&'static str] },
    /// a number on the grid min, min + step, ..= max (max on the grid:
    /// check()). A value off the grid is drawn as it is, and an edit goes to
    /// the next grid value; a value out of range is drawn at the nearer end,
    /// the state left. wrap: a key or a tap past max to min and back (a drag
    /// held at the ends), else held
    Number { x: u16, y: u16, id: A::Num, min: i16, max: i16, step: u16, wrap: bool, format: Format },
    /// a character: space, A-Z, a-z, 0-9
    Char { x: u16, y: u16, id: A::Num },
    /// a bar on the grid min, min + step, ..= max (min not below 0, max on
    /// the grid: check()); a value off the grid or out of range drawn at the nearest
    /// grid value (ties down), the state left, an edit from there. width
    /// pixels, or 0: a pixel per step to max; times scale (1, 2, 4); wrap:
    /// a key or a tap past max to min and back (a drag held at the ends);
    /// value: the number after the bar
    Bar { x: u16, y: u16, id: A::Num, min: i16, max: i16, step: u16, width: u16, scale: u8, wrap: bool, value: bool },
    /// a scroll group: visible rows of rows, the first at y, one bar apart;
    /// the y of a row item is not read; choice and list rows at x
    Scroll { x: u16, y: u16, visible: u8, rows: Rows<A> },
    /// a choice through a screen of its own: the option chosen; select
    /// goes to page, which has a scroll group of Rows::Choice
    Choose { x: u16, y: u16, id: A::Sel, options: &'static [&'static str], page: A::Page },
    /// an option line of a list from the state, its text at the right of
    /// width pixels
    ListLine { x: u16, y: u16, id: A::List, width: u16 },
    /// a choice of a list from the state through a screen of its own: page
    /// has a scroll group of Rows::List
    ListChoose { x: u16, y: u16, id: A::List, page: A::Page },
    /// a picture: the region x, y (its top), w, h, drawn by App::draw();
    /// not a field; not in a scroll group
    Picture { x: u16, y: u16, w: u16, h: u16, id: A::Picture },
}

// Copy without A: Copy (a derive would ask for it): the ids are Copy
impl<A: App> Clone for Action<A> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<A: App> Copy for Action<A> {}
impl<A: App> Clone for Rows<A> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<A: App> Copy for Rows<A> {}
impl<A: App> Clone for Item<A> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<A: App> Copy for Item<A> {}

impl<A: App> Item<A> {
    pub const fn y(&self) -> u16 {
        match *self {
            Item::Label { y, .. }
            | Item::Text { y, .. }
            | Item::Icon { y, .. }
            | Item::Button { y, .. }
            | Item::Check { y, .. }
            | Item::Radio { y, .. }
            | Item::Option { y, .. }
            | Item::Number { y, .. }
            | Item::Char { y, .. }
            | Item::Bar { y, .. }
            | Item::Scroll { y, .. }
            | Item::Choose { y, .. }
            | Item::ListLine { y, .. }
            | Item::ListChoose { y, .. }
            | Item::Picture { y, .. } => y,
        }
    }

    /// The item with its baseline at y: a row of a scroll group.
    pub fn with_y(mut self, y: u16) -> Self {
        match &mut self {
            Item::Label { y: v, .. }
            | Item::Text { y: v, .. }
            | Item::Icon { y: v, .. }
            | Item::Button { y: v, .. }
            | Item::Check { y: v, .. }
            | Item::Radio { y: v, .. }
            | Item::Option { y: v, .. }
            | Item::Number { y: v, .. }
            | Item::Char { y: v, .. }
            | Item::Bar { y: v, .. }
            | Item::Scroll { y: v, .. }
            | Item::Choose { y: v, .. }
            | Item::ListLine { y: v, .. }
            | Item::ListChoose { y: v, .. }
            | Item::Picture { y: v, .. } => *v = y,
        }
        self
    }

    /// The cursor can take it.
    pub const fn selectable(&self) -> bool {
        match self {
            Item::Label { .. } | Item::Text { .. } | Item::Icon { .. } | Item::Picture { .. } => false,
            Item::Scroll { rows: Rows::Items(r), .. } => !r.is_empty(),
            Item::Scroll { rows: Rows::Choice { options, .. }, .. } => !options.is_empty(),
            _ => true,
        }
    }
}

pub struct Form<A: App> {
    pub id: A::Page,
    pub items: &'static [Item<A>],
}

/// A user interface: its forms, its text font, the icon font and the items
/// of the status row, drawn above every form. One per language.
pub struct Ui<A: App> {
    pub forms: &'static [Form<A>],
    pub font: Font,
    pub icons: Font,
    pub status: &'static [Item<A>],
    /// the height of a text line, the bar of a field and a row of a
    /// scroll group, in tile rows: 4 for a font of 24 pixels. An item draws
    /// only in its tile rows; check() stops the build on an item that takes
    /// more (DESIGN.md, An item draws only in its tile rows).
    pub line_tile_rows: u16,
}

/// The events of update().
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
// one line a variant: rustfmt splits every variant once one has a doc comment
#[rustfmt::skip]
pub enum Event {
    Next,
    Prev,
    Select,
    Home,
    Up,
    Down,
    /// draw the whole form again, for values the application changed
    Refresh,
    /// draw the status row again
    Status,
    Light,
    Dark,
    /// a tap on a touch screen at pixel (x, y) of the screen: the nearest
    /// field takes the focus and acts (Menu::update(), Touch)
    Tap { x: u16, y: u16 },
    /// one form back, as a Back button; the first form when there is none
    Back,
    /// the value of the field with the focus size steps up or down, the
    /// same in either edit mode, never entering an edit mode, held at its
    /// ends, never wrapping: a number by size, a bar by size times its
    /// step, an option line or a list line by size entries, a character by
    /// size through space, 0-9, A-Z, a-z; other fields: nothing (a touch
    /// panel's drag left and right: a drag to the right takes a two-entry
    /// choice to its second entry and keeps it there)
    Step { up: bool, size: u8 },
    /// the focus n fields down or up (rows of a scroll group too), held at
    /// the first and the last, never wrapping, never entering an edit mode
    /// (a touch panel's drag up and down; Next and Prev, for keys, wrap)
    Move { down: bool, n: u8 },
}

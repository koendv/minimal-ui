// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! Scroll groups by an algorithm, not by eye: in every state a scroll group
//! must look exactly as its visible rows would as plain items, at y, y +
//! 32, ..., with the focus on the same row. The plain items are checked
//! against mui_2bpp's C frames elsewhere; here they are the reference. The
//! comparison is of the whole panel RAM of the simulator after each event,
//! so a partial update that leaves something behind shows. The marks for
//! more rows above and below are not plain items: where one is expected,
//! the corner of its row must differ from the plain rendering and be the
//! same each time; where none is, the corner must match.
//!
//! All states: the expected state (the focus before the group, on a row of
//! it, or after it; the first row shown) is kept by a model of next, prev
//! and Move, while a walk of events goes through the group by every way in
//! (from the field before, from the field after, by the wrap, by Move of
//! several rows). Every reachable (first row shown, focused row) is
//! visited, as asserted. Choice rows, list rows and item rows; groups of 1,
//! 3 and 4 visible rows; fewer rows than visible, as many, more; the chosen
//! entry first and last; both edit modes. An empty list: its area stays
//! empty.

mod fonts {
    include!("fonts/noto_sc_24.rs");
    include!("fonts/icons_20.rs");
}

use minimal_ui::display::ST7789_ADAFRUIT;
use minimal_ui::screen::{buffer_len, map_len, tx_len, Screen};
use minimal_ui::{Action, App, Display, Edit, Event, Font, Form, Item, Memory, Menu, Panel, Rgb444, Rows, SpiBus, Ui, Width};
use minimal_ui::sim::{model, Model, NoDelay, RAM_W};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Test,
    /// the page of a list alone
    Pick,
}
#[derive(Clone, Copy)]
enum Flag {}
#[derive(Clone, Copy)]
enum Num {}
#[derive(Clone, Copy)]
enum Sel {
    /// the choice of the group
    C,
    /// the list's choice, for the reference's radio rows
    M,
}
#[derive(Clone, Copy, PartialEq)]
enum Txt {}
#[derive(Clone, Copy)]
enum Level {}
#[derive(Clone, Copy)]
enum List {
    L,
}

const NAMES: [&str; 7] = ["alpha", "beta", "gamma", "delta", "omega", "sigma", "kappa"];

/// U: the up/down edit mode, else select
#[derive(Clone)]
struct S<const U: bool> {
    c: u8,
    m: u8,
    len: u16,
    lsel: u16,
}

/// No picture: an empty enum, no picture path kept.
#[derive(Clone, Copy, PartialEq)]
enum No {}

impl<const U: bool> App for S<U> {
    type Page = Page;
    type Flag = Flag;
    type Num = Num;
    type Sel = Sel;
    type Txt = Txt;
    type Level = Level;
    type List = List;
    type Exit = No;
    type Picture = No;
    type Theme = minimal_ui::DefaultTheme;
    const EDIT: Edit = if U { Edit::UpDown } else { Edit::Select };

    fn sel(&mut self, id: Sel) -> &mut u8 {
        match id {
            Sel::C => &mut self.c,
            Sel::M => &mut self.m,
        }
    }
    fn list_len(&mut self, _: List) -> u16 {
        self.len
    }
    fn list_text(&mut self, _: List, i: u16, out: &mut dyn core::fmt::Write) {
        let _ = out.write_str(NAMES[i as usize]);
    }
    fn list_sel(&mut self, _: List) -> &mut u16 {
        &mut self.lsel
    }
}

static SCREEN: Screen = Screen::MUI_2BPP;
const TEXT: Font = Font(&fonts::NOTO_SC_24);
const ICONS: Font = Font(&fonts::ICONS_20);
/// the group's first row, the pitch of its rows
const Y: u16 = 104;
const PITCH: u16 = 32;
/// the corner where the marks for more rows are drawn: from this column
const MARK_X: usize = 208;

#[derive(Clone, Copy, Debug)]
enum Kind {
    Choice(usize),
    List(usize),
    Items(usize),
}

impl Kind {
    fn n(self) -> usize {
        match self {
            Kind::Choice(n) | Kind::List(n) | Kind::Items(n) => n,
        }
    }
}

/// Where the focus is.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Focus {
    Before,
    Row(usize),
    After,
}

/// The expected state: the focus, and the first row shown.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Want {
    focus: Focus,
    top: usize,
}

/// The model of the menu's movement through a form of: a button before,
/// the group of n rows, v visible, a button after. The group stays where
/// it was left: entered from above at its top, from below at its end.
fn next(w: Want, n: usize, v: usize) -> Want {
    match w.focus {
        Focus::Before => Want { focus: Focus::Row(0), top: 0 },
        Focus::Row(r) if r + 1 < n => Want { focus: Focus::Row(r + 1), top: if r + 1 >= w.top + v { w.top + 1 } else { w.top } },
        Focus::Row(_) => Want { focus: Focus::After, top: w.top },
        // the wrap: to the first field
        Focus::After => Want { focus: Focus::Before, top: w.top },
    }
}

fn prev(w: Want, n: usize, v: usize) -> Want {
    match w.focus {
        // the wrap: to the last field
        Focus::Before => Want { focus: Focus::After, top: w.top },
        Focus::Row(r) if r > 0 => Want { focus: Focus::Row(r - 1), top: w.top.min(r - 1) },
        Focus::Row(_) => Want { focus: Focus::Before, top: w.top },
        Focus::After => Want { focus: Focus::Row(n - 1), top: n.saturating_sub(v) },
    }
}

/// Move: as next or prev, n times, held at the first and the last field.
fn moved(mut w: Want, down: bool, k: u8, n: usize, v: usize) -> Want {
    for _ in 0..k {
        if (down && w.focus == Focus::After) || (!down && w.focus == Focus::Before) {
            break;
        }
        w = if down { next(w, n, v) } else { prev(w, n, v) };
    }
    w
}

fn leak<T>(v: Vec<T>) -> &'static [T] {
    Box::leak(v.into_boxed_slice())
}

/// The rows of the group, all of them.
fn rows<const U: bool>(kind: Kind) -> Rows<S<U>> {
    match kind {
        Kind::Choice(n) => Rows::Choice { id: Sel::C, options: &NAMES[..n] },
        Kind::List(_) => Rows::List(List::L),
        Kind::Items(n) => Rows::Items(leak(
            (0..n).map(|k| Item::Button { x: 8, y: 0, text: NAMES[k], action: Action::Goto(Page::Test), width: Width::Full }).collect(),
        )),
    }
}

fn frame<const U: bool>(middle: Vec<Item<S<U>>>) -> Ui<S<U>> {
    let mut items = vec![
        Item::Label { x: 8, y: 40, text: "SCROLL" },
        Item::Button { x: 120, y: 72, text: "Before", action: Action::Goto(Page::Test), width: Width::Min },
    ];
    items.extend(middle);
    items.push(Item::Button { x: 8, y: 232, text: "After", action: Action::Goto(Page::Test), width: Width::Full });
    let ui = Ui { forms: leak(vec![Form { id: Page::Test, items: leak(items) }]), font: TEXT, icons: ICONS, status: &[], line_tile_rows: 4 };
    // the layout only: a lone choice screen has no form to go back to
    assert!(minimal_ui::check_layout(&ui, &SCREEN));
    ui
}

/// The form under test.
fn group_ui<const U: bool>(kind: Kind, v: usize) -> Ui<S<U>> {
    frame(vec![Item::Scroll { x: 16, y: Y, visible: v as u8, rows: rows(kind) }])
}

/// The reference: the visible rows as plain items.
fn plain_ui<const U: bool>(kind: Kind, v: usize, top: usize) -> Ui<S<U>> {
    let shown = v.min(kind.n() - top);
    let items = (0..shown)
        .map(|k| {
            let (r, y) = (top + k, Y + PITCH * k as u16);
            match kind {
                Kind::Choice(_) => Item::Radio { x: 16, y, id: Sel::C, value: r as u8, text: NAMES[r] },
                Kind::List(_) => Item::Radio { x: 16, y, id: Sel::M, value: r as u8, text: NAMES[r] },
                Kind::Items(_) => match rows::<U>(kind) {
                    Rows::Items(all) => all[r].with_y(y),
                    _ => unreachable!(),
                },
            }
        })
        .collect();
    frame(items)
}

/// A menu on the simulator, started.
struct Sim<const U: bool> {
    m: Rc<RefCell<Model>>,
    menu: Menu<'static, S<U>, SpiBus<'static, minimal_ui::sim::Spi, minimal_ui::sim::Dc>>,
    y_off: usize,
}

impl<const U: bool> Sim<U> {
    fn new(ui: Ui<S<U>>, st: &mut S<U>) -> Self {
        let (m, spi, dc) = model();
        let tx: &'static mut [u8] = Box::leak(vec![0u8; tx_len::<Rgb444>(SCREEN.width_px)].into_boxed_slice());
        let mut display = Display::new(SpiBus::new(spi, dc, tx), Panel::P240X280, Rgb444);
        display.init(ST7789_ADAFRUIT, &mut NoDelay).unwrap();
        display.on(&mut NoDelay).unwrap();
        let y_off = display.panel.y_offset as usize;
        let bitmap: &'static mut [u8] = Box::leak(vec![0u8; buffer_len(SCREEN.width_px, SCREEN.tile_rows())].into_boxed_slice());
        let map: &'static mut [u8] = Box::leak(vec![0u8; map_len(SCREEN.width_px, SCREEN.tile_rows())].into_boxed_slice());
        let ui: &'static Ui<S<U>> = Box::leak(Box::new(ui));
        let mut menu: Menu<'_, _, _, _, 2> = Menu::new(&SCREEN, display, Memory { bitmap, map }, ui);
        menu.update(Event::Refresh, st).unwrap();
        Sim { m, menu, y_off }
    }

    /// The 240 x 240 of the screen in the panel RAM, from row y_off.
    fn screen(&self) -> Vec<u16> {
        self.m.borrow().ram[self.y_off * RAM_W..(self.y_off + 240) * RAM_W].to_vec()
    }
}

/// The corner of the visible row k, where its marks go: (rows, columns).
fn corner(k: usize) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
    let ry = (Y + PITCH * k as u16) as usize;
    (ry - 24..ry + 8, MARK_X..240)
}

fn region(screen: &[u16], k: usize) -> Vec<u16> {
    let (ys, xs) = corner(k);
    ys.flat_map(|y| xs.clone().map(move |x| (x, y))).map(|(x, y)| screen[y * 240 + x]).collect()
}

/// One case: the walk, each state against its reference.
struct Case<const U: bool> {
    kind: Kind,
    v: usize,
    st: S<U>,
    plain: HashMap<(usize, Option<usize>, u8), Vec<u16>>,
    marks: HashMap<(usize, bool, bool, bool), Vec<u16>>,
    seen: BTreeSet<(usize, usize)>,
}

impl<const U: bool> Case<U> {
    fn new(kind: Kind, v: usize, chosen: usize) -> Self {
        let st = S { c: chosen as u8, m: chosen as u8, len: kind.n() as u16, lsel: chosen as u16 };
        Case { kind, v, st, plain: HashMap::new(), marks: HashMap::new(), seen: BTreeSet::new() }
    }

    /// The reference screen of the state w.
    fn reference(&mut self, w: Want) -> Vec<u16> {
        let shown = self.v.min(self.kind.n() - w.top);
        let (focus_row, nexts) = match w.focus {
            Focus::Before => (None, 0),
            Focus::Row(r) => (Some(r), 1 + (r - w.top) as u8),
            Focus::After => (None, 1 + shown as u8),
        };
        let key = (w.top, focus_row, nexts);
        if let Some(s) = self.plain.get(&key) {
            return s.clone();
        }
        let mut st = self.st.clone();
        let mut sim = Sim::new(plain_ui(self.kind, self.v, w.top), &mut st);
        for _ in 0..nexts {
            sim.menu.update(Event::Next, &mut st).unwrap();
        }
        let s = sim.screen();
        self.plain.insert(key, s.clone());
        s
    }

    fn compare(&mut self, sim: &Sim<U>, w: Want, what: &str) {
        let n = self.kind.n();
        let got = sim.screen();
        let want = self.reference(w);
        let shown = self.v.min(n - w.top);
        let mut skip = vec![false; 240 * 240];
        for k in 0..shown {
            let above = k == 0 && w.top > 0;
            let below = k == shown - 1 && w.top + shown < n;
            let (g, r) = (region(&got, k), region(&want, k));
            if !above && !below {
                continue;
            }
            let (ys, xs) = corner(k);
            for y in ys {
                for x in xs.clone() {
                    skip[y * 240 + x] = true;
                }
            }
            assert_ne!(g, r, "{what}: {:?} v {} {w:?}: no mark in row {k}", self.kind, self.v);
            let focused = w.focus == Focus::Row(w.top + k);
            match self.marks.get(&(k, above, below, focused)) {
                Some(m) => assert_eq!(&g, m, "{what}: {:?} v {} {w:?}: the mark in row {k} differs", self.kind, self.v),
                None => {
                    self.marks.insert((k, above, below, focused), g);
                }
            }
        }
        if let Some(i) = (0..240 * 240).find(|&i| !skip[i] && got[i] != want[i]) {
            panic!("{what}: {:?} v {} {w:?}: pixel ({}, {}) {:03x}, the reference {:03x}", self.kind, self.v, i % 240, i / 240, got[i], want[i]);
        }
        if let Focus::Row(r) = w.focus {
            self.seen.insert((w.top, r));
        }
    }

    fn run(mut self) {
        let (n, v) = (self.kind.n(), self.v);
        let mut st = self.st.clone();
        let mut sim = Sim::new(group_ui(self.kind, v), &mut st);
        let mut w = Want { focus: Focus::Before, top: 0 };
        self.compare(&sim, w, "start");
        // a fixed walk first: down through all rows, back up, in from below
        // by the wrap, Move of several rows; then pseudo-random events
        let mut events: Vec<Event> = Vec::new();
        events.extend(std::iter::repeat_n(Event::Next, n + 2));
        events.extend(std::iter::repeat_n(Event::Prev, n + 3));
        events.extend([Event::Move { down: true, n: 3 }, Event::Move { down: true, n: 2 }, Event::Move { down: false, n: 4 }]);
        let mut seed: u32 = 0x1234_5678 ^ (n as u32 * 31 + v as u32);
        for _ in 0..12 * n + 20 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let r = seed >> 16;
            events.push(match r % 10 {
                0..=3 => Event::Next,
                4..=7 => Event::Prev,
                _ => Event::Move { down: r & 0x100 != 0, n: 1 + (r >> 9) as u8 % 4 },
            });
        }
        for (i, e) in events.iter().enumerate() {
            sim.menu.update(*e, &mut st).unwrap();
            w = match *e {
                Event::Next => next(w, n, v),
                Event::Prev => prev(w, n, v),
                Event::Move { down, n: k } => moved(w, down, k, n, v),
                _ => unreachable!(),
            };
            self.compare(&sim, w, &format!("event {i} {e:?}"));
        }
        let shown = v.min(n);
        let all: BTreeSet<(usize, usize)> = (0..=n - shown).flat_map(|t| (t..t + shown).map(move |r| (t, r))).collect();
        assert_eq!(self.seen, all, "{:?} v {}: states not visited", self.kind, v);
    }
}

fn cases<const U: bool>() -> usize {
    let mut count = 0;
    for v in [1, 3, 4] {
        for n in [1, 2, 3, 4, 7] {
            for chosen in [0, n - 1] {
                Case::<U>::new(Kind::Choice(n), v, chosen).run();
                Case::<U>::new(Kind::List(n), v, chosen).run();
                count += 2;
            }
            Case::<U>::new(Kind::Items(n), v, 0).run();
            count += 1;
        }
    }
    count
}

#[test]
fn scroll_groups_select_mode() {
    assert_eq!(cases::<false>(), 75);
}

#[test]
fn scroll_groups_up_down_mode() {
    assert_eq!(cases::<true>(), 75);
}

/// An empty list: the focus may rest on the group, its area stays empty.
#[test]
fn an_empty_list_draws_nothing() {
    let mut st = S::<false> { c: 0, m: 0, len: 0, lsel: 0 };
    let mut sim = Sim::new(group_ui(Kind::List(0), 3), &mut st);
    let empty = Sim::new(frame::<false>(vec![]), &mut st.clone()).screen();
    for e in [Event::Next, Event::Next, Event::Prev, Event::Move { down: true, n: 3 }, Event::Move { down: false, n: 3 }, Event::Next] {
        sim.menu.update(e, &mut st).unwrap();
        let got = sim.screen();
        for y in (Y as usize - 24)..(Y + 3 * PITCH - 24) as usize {
            for x in 0..240 {
                assert_eq!(got[y * 240 + x], empty[y * 240 + x], "{e:?}: pixel ({x}, {y}) in the empty list's area");
            }
        }
    }
}

/// A step on the line of an empty list: held at 0, no panic.
#[test]
fn a_step_on_an_empty_list() {
    let mut st = S::<false> { c: 0, m: 0, len: 0, lsel: 0 };
    let mut sim = Sim::new(frame(vec![Item::ListLine { x: 16, y: Y, id: List::L, width: 96 }]), &mut st);
    for e in [Event::Next, Event::Step { up: true, size: 1 }, Event::Step { up: false, size: 3 }] {
        sim.menu.update(e, &mut st).unwrap();
        assert_eq!(st.lsel, 0, "{e:?}");
    }
}

/// A form of an empty list alone: select on its ListChoose opens it (no
/// hang: the focus rests on the list), select there goes back. An empty
/// list draws a blank value, the ListChoose no bar: the page of the list
/// told by its title.
#[test]
fn a_form_of_an_empty_list_alone() {
    let forms = vec![
        Form { id: Page::Test, items: leak(vec![Item::ListChoose { x: 8, y: Y, id: List::L, page: Page::Pick }]) },
        Form {
            id: Page::Pick,
            items: leak(vec![
                Item::Label { x: 8, y: 40, text: "PICK" },
                Item::Scroll { x: 16, y: Y, visible: 3, rows: Rows::List(List::L) },
            ]),
        },
    ];
    let ui = Ui { forms: leak(forms), font: TEXT, icons: ICONS, status: &[], line_tile_rows: 4 };
    assert!(minimal_ui::check(&ui, &SCREEN));
    let mut st = S::<false> { c: 0, m: 0, len: 0, lsel: 0 };
    let mut sim = Sim::new(ui, &mut st);
    let parent = sim.screen();
    sim.menu.update(Event::Select, &mut st).unwrap();
    assert_ne!(sim.screen(), parent, "select opens the page of the list");
    sim.menu.update(Event::Select, &mut st).unwrap();
    assert_eq!(sim.screen(), parent, "select on the empty list goes back");
}

/// The page of a list entered by goto(): select on a row has no form to
/// go back to, and goes to the first form.
#[test]
fn a_list_page_by_goto_goes_to_the_first_form() {
    let ui = || {
        let forms = vec![
            Form { id: Page::Test, items: leak(vec![Item::ListChoose { x: 8, y: Y, id: List::L, page: Page::Pick }]) },
            Form { id: Page::Pick, items: leak(vec![Item::Scroll { x: 16, y: Y, visible: 3, rows: Rows::List(List::L) }]) },
        ];
        Ui { forms: leak(forms), font: TEXT, icons: ICONS, status: &[], line_tile_rows: 4 }
    };
    // the first form with row 1 chosen, as at the start
    let mut chosen = S::<false> { c: 0, m: 0, len: 3, lsel: 1 };
    let first = Sim::new(ui(), &mut chosen).screen();
    let mut st = S::<false> { c: 0, m: 0, len: 3, lsel: 0 };
    let mut sim = Sim::new(ui(), &mut st);
    sim.menu.goto(Page::Pick, 1, &mut st);
    sim.menu.update(Event::Refresh, &mut st).unwrap();
    assert_ne!(sim.screen(), first, "on the page of the list");
    sim.menu.update(Event::Select, &mut st).unwrap();
    assert_eq!(st.lsel, 1, "the row chosen");
    assert_eq!(sim.screen(), first, "select: the first form");
}

/// The cursor kept across an empty list: the list one stop, so the focus
/// comes back to the field after it.
#[test]
fn the_cursor_kept_after_an_empty_list() {
    let mut st = S::<false> { c: 0, m: 0, len: 0, lsel: 0 };
    let mut sim = Sim::new(group_ui(Kind::List(0), 3), &mut st);
    // Before, the list, After
    sim.menu.update(Event::Next, &mut st).unwrap();
    sim.menu.update(Event::Next, &mut st).unwrap();
    let on_after = sim.screen();
    // After goes to its own form, the cursor kept for it
    sim.menu.update(Event::Select, &mut st).unwrap();
    assert_eq!(sim.screen(), on_after, "the focus back on After");
}

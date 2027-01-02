// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The checks of a user interface at compile time:
//!
//! ```ignore
//! const _: () = assert!(minimal_ui::check(&UI, &SCREEN));
//! ```
//!
//! A mistake stops the build with the message of its rule; stable Rust
//! cannot say which item, so each rule says what is wrong. Nothing of the
//! checks stays in the program.
//!
//! check_layout(): the forms one by one, the items on the screen. check():
//! that, and the paths through the forms: from the first form every button
//! and every choice followed, Back keeping STACK forms (menu.rs) as the
//! menu does; a Back with no form to go back to, Back running out of the
//! forms it keeps, and a loop with no way back to the first form, are
//! mistakes. Forms the application enters itself (Menu::goto) are not
//! followed: for user interfaces entered that way, check_layout() alone.
//!
//! The form ids are compared by their bytes: a const fn cannot call the
//! application's `==`; a `Page` without data has one byte pattern per page.
//!
//! For compile time and the PC: the paths take some 60 KB of memory, more
//! than an MCU's stack.

use crate::font::Font;
use crate::layout::{self, bar_rows, pitch};
use crate::menu::STACK;
use crate::screen::Screen;
use crate::ui::{Action, App, Format, Item, Rows, Ui, Width};

/// The checks of ui on screen, the layout and the paths through the forms;
/// panics with the message of the rule broken.
pub const fn check<A: App>(ui: &Ui<A>, screen: &Screen) -> bool {
    check_layout(ui, screen);
    match paths(ui) {
        Paths::Fine => true,
        Paths::NoForm => panic!("check: a Back with no form to go back to"),
        Paths::RunOut => panic!(
            "check: Back runs out of the forms it keeps: increase STACK (minimal-ui, src/menu.rs), or break a loop of gotos through forms with a Back"
        ),
        Paths::Trap => panic!("check: a loop with no way back to the first form"),
    }
}

/// The checks of the layout of ui on screen, each form on its own, and the
/// form ids; panics with the message of the rule broken.
pub const fn check_layout<A: App>(ui: &Ui<A>, screen: &Screen) -> bool {
    if core::mem::size_of::<A::Page>() > 1 {
        panic!("check: a form id is an enum without data, of at most 256 forms");
    }
    if ui.forms.is_empty() {
        panic!("check: a user interface without forms");
    }
    let (a, d) = (ui.font.ascent(), ui.font.descent());
    let status = screen.status_tile_rows as i32 * 8;
    if ui.line_tile_rows == 0 {
        panic!("check: Ui::line_tile_rows is 0");
    }
    let mut k = 0;
    while k < ui.status.len() {
        // the status row: the icons, in the icon font
        item(&ui.status[k], screen, ui.icons.ascent(), d, 0);
        line(&ui.status[k], screen, a, d, ui.line_tile_rows);
        edges(&ui.status[k], &ui.icons, &ui.icons, screen);
        k += 1;
    }
    status_tiles(ui.status, &ui.font, &ui.icons, screen);
    let mut f = 0;
    while f < ui.forms.len() {
        let items = ui.forms[f].items;
        let mut any = false;
        let mut i = 0;
        while i < items.len() {
            item(&items[i], screen, a, d, status);
            line(&items[i], screen, a, d, ui.line_tile_rows);
            edges(&items[i], &ui.font, &ui.icons, screen);
            grid(&items[i]);
            // or a picture: the application takes the select, and goto()
            any |= items[i].selectable() || matches!(items[i], Item::Scroll { rows: Rows::List(_), .. } | Item::Picture { .. });
            i += 1;
        }
        if !any {
            panic!("check: a form has no field the cursor can take");
        }
        // one scroll group a form: the menu keeps one scroll position, the
        // group where it was left
        let mut groups = 0;
        let mut g = 0;
        while g < items.len() {
            if let Item::Scroll { .. } = items[g] {
                groups += 1;
            }
            g += 1;
        }
        if groups > 1 {
            panic!("check: two scroll groups on a form: one a form");
        }
        own_tiles(items, &ui.font, &ui.icons, screen);
        f += 1;
    }
    ids(ui);
    true
}

/// An item draws only in its tile rows (DESIGN.md): the bar of its line, as
/// menu.rs finds its tile rows (the text font, the padding of a bar, a
/// pixel of overhang ignored), takes at most line tile rows. More: its y off
/// the grid of tiles, or the font too tall. The rows of a scroll group are
/// whole tiles apart: its first row stands for all.
const fn line<A: App>(it: &Item<A>, screen: &Screen, a: i32, d: i32, line: u16) {
    // a picture: its region, as tall as it is
    if let Item::Picture { .. } = *it {
        return;
    }
    let (top, h) = bar_rows(it.y() as i32, a, d);
    let (r0, r1) = crate::roles::tile_span(top, h, screen.height_px as i32);
    if r1 - r0 > line as i32 {
        panic!("check: an item takes more tile rows than Ui::line_tile_rows: its y off the grid of tiles, or the font too tall");
    }
}

/*=== the paths through the forms ===*/

/// the most forms of a user interface for the paths: a form in a byte
const FORMS: usize = 255;
/// the most states (a form and the forms Back keeps) the paths reach
const STATES: usize = 4096;
/// the hash table of the states: a power of two, twice STATES
const SLOTS: usize = 8192;

/// Two values the same, by their bytes: the form ids of the application.
const fn same<T>(a: &T, b: &T) -> bool {
    let n = core::mem::size_of::<T>();
    let (a, b) = (a as *const T as *const u8, b as *const T as *const u8);
    let mut i = 0;
    while i < n {
        // SAFETY: both point to a T of n bytes; a Page of at most one byte, as
        // check_layout() requires first, has no padding
        if unsafe { *a.add(i) != *b.add(i) } {
            return false;
        }
        i += 1;
    }
    true
}

/// Each form id once.
const fn ids<A: App>(ui: &Ui<A>) {
    let forms = ui.forms;
    let mut i = 0;
    while i < forms.len() {
        let mut j = i + 1;
        while j < forms.len() {
            if same(&forms[i].id, &forms[j].id) {
                panic!("check: a form id used twice");
            }
            j += 1;
        }
        i += 1;
    }
}

/// The form of a page.
const fn form_of<A: App>(ui: &Ui<A>, page: &A::Page) -> usize {
    let mut f = 0;
    while f < ui.forms.len() {
        if same(&ui.forms[f].id, page) {
            return f;
        }
        f += 1;
    }
    panic!("check: a button or a choice goes to a form that does not exist")
}

/// What a field does to the forms shown.
#[derive(Clone, Copy)]
enum Act {
    /// to a form, the form shown kept for Back (a goto button, a choice)
    Goto(usize),
    /// back to the form kept last (a back button, a row of a choice screen)
    Back,
    /// out of the menu: the application has the display
    Exit,
}

/// The act of an item, the rows of a scroll group not counted.
const fn act_of<A: App>(ui: &Ui<A>, it: &Item<A>) -> Option<Act> {
    match it {
        Item::Button { action: Action::Goto(p), .. } => Some(Act::Goto(form_of(ui, p))),
        Item::Button { action: Action::Back, .. } => Some(Act::Back),
        Item::Button { action: Action::Exit(_), .. } => Some(Act::Exit),
        Item::Choose { page, .. } | Item::ListChoose { page, .. } => Some(Act::Goto(form_of(ui, page))),
        Item::Scroll { rows: Rows::Choice { .. } | Rows::List(_), .. } => Some(Act::Back),
        _ => None,
    }
}

/// The k-th act of form f, the rows of its scroll groups in their place;
/// None past the last.
const fn act<A: App>(ui: &Ui<A>, f: usize, k: usize) -> Option<Act> {
    let items = ui.forms[f].items;
    let mut n = 0;
    let mut i = 0;
    while i < items.len() {
        if let Item::Scroll { rows: Rows::Items(rows), .. } = items[i] {
            let mut r = 0;
            while r < rows.len() {
                if let Some(a) = act_of(ui, &rows[r]) {
                    if n == k {
                        return Some(a);
                    }
                    n += 1;
                }
                r += 1;
            }
        } else if let Some(a) = act_of(ui, &items[i]) {
            if n == k {
                return Some(a);
            }
            n += 1;
        }
        i += 1;
    }
    None
}

/// A state: the form shown, the number of forms kept, whether a form was
/// forgotten on the way (the oldest, Back keeping STACK), the forms kept,
/// the oldest first.
const FORM: usize = 0;
const KEPT: usize = 1;
const FORGOT: usize = 2;
const W: usize = 3 + STACK;
type State = [u8; W];

/// The state after an act: Ok, or Err for a Back with no form kept; None
/// for an exit.
const fn next(s: &State, a: Act) -> Option<Result<State, ()>> {
    let mut t = *s;
    let n = s[KEPT] as usize;
    match a {
        // the first form: no form kept (menu.rs, goto_form())
        Act::Goto(0) => Some(Ok([0; W])),
        Act::Goto(to) => {
            if STACK == 0 {
                t[FORGOT] = 1;
            } else if n < STACK {
                t[3 + n] = s[FORM];
                t[KEPT] = n as u8 + 1;
            } else {
                // the oldest forgotten
                let mut i = 0;
                while i + 1 < STACK {
                    t[3 + i] = s[3 + i + 1];
                    i += 1;
                }
                t[3 + STACK - 1] = s[FORM];
                t[FORGOT] = 1;
            }
            t[FORM] = to as u8;
            Some(Ok(t))
        }
        Act::Back => {
            if n == 0 {
                return Some(Err(()));
            }
            t[FORM] = s[3 + n - 1];
            t[3 + n - 1] = 0;
            t[KEPT] = n as u8 - 1;
            Some(Ok(t))
        }
        Act::Exit => None,
    }
}

const fn equal(a: &State, b: &State) -> bool {
    let mut i = 0;
    while i < W {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// the slot of a state in the hash table (FNV-1a)
const fn slot(s: &State) -> usize {
    let mut h: u32 = 0x811C_9DC5;
    let mut i = 0;
    while i < W {
        h = (h ^ s[i] as u32).wrapping_mul(0x0100_0193);
        i += 1;
    }
    h as usize & (SLOTS - 1)
}

/// The index of a state among those found, by the table.
const fn find(states: &[State; STATES], table: &[u16; SLOTS], s: &State) -> Option<usize> {
    let mut h = slot(s);
    while table[h] != 0 {
        if equal(&states[table[h] as usize - 1], s) {
            return Some(table[h] as usize - 1);
        }
        h = (h + 1) & (SLOTS - 1);
    }
    None
}

enum Paths {
    Fine,
    /// a Back with no form kept, nothing forgotten on the way
    NoForm,
    /// a Back with no form kept, a form forgotten on the way
    RunOut,
    /// a state with no way back to the first form, nor out
    Trap,
}

/// The paths from the first form: every state reached, breadth first, each
/// act of its form followed; then, from every one, a way back to the first
/// form (or out, by an exit).
const fn paths<A: App>(ui: &Ui<A>) -> Paths {
    if ui.forms.is_empty() {
        return Paths::Fine;
    }
    if ui.forms.len() > FORMS {
        panic!("check: more than 255 forms");
    }
    let mut states = [[0u8; W]; STATES];
    // index + 1 of a state in states, by its slot
    let mut table = [0u16; SLOTS];
    let mut n = 1;
    table[slot(&states[0])] = 1;
    let mut i = 0;
    while i < n {
        let s = states[i];
        let mut k = 0;
        while let Some(a) = act(ui, s[FORM] as usize, k) {
            k += 1;
            let t = match next(&s, a) {
                None => continue,
                Some(Err(())) => return if s[FORGOT] == 0 { Paths::NoForm } else { Paths::RunOut },
                Some(Ok(t)) => t,
            };
            if find(&states, &table, &t).is_none() {
                if n == STATES {
                    panic!("check: too many paths through the forms to check");
                }
                states[n] = t;
                n += 1;
                let mut h = slot(&t);
                while table[h] != 0 {
                    h = (h + 1) & (SLOTS - 1);
                }
                table[h] = n as u16;
            }
        }
        i += 1;
    }
    // home: the first form, or an exit; then each state with an act to a
    // state at home, until no more
    let mut home = [false; STATES];
    i = 0;
    while i < n {
        home[i] = states[i][FORM] == 0;
        let mut k = 0;
        while let Some(a) = act(ui, states[i][FORM] as usize, k) {
            home[i] |= matches!(a, Act::Exit);
            k += 1;
        }
        i += 1;
    }
    let mut more = true;
    while more {
        more = false;
        // backwards: the states found later mostly lead to earlier ones
        i = n;
        while i > 0 {
            i -= 1;
            if home[i] {
                continue;
            }
            let s = states[i];
            let mut k = 0;
            while let Some(a) = act(ui, s[FORM] as usize, k) {
                k += 1;
                if let Some(Ok(t)) = next(&s, a)
                    && let Some(j) = find(&states, &table, &t)
                    && home[j]
                {
                    home[i] = true;
                    more = true;
                    break;
                }
            }
        }
    }
    i = 0;
    while i < n {
        if !home[i] {
            return Paths::Trap;
        }
        i += 1;
    }
    Paths::Fine
}

/// An item: on the screen, below the top (the status row for the items of
/// a form), its values in order.
const fn item<A: App>(it: &Item<A>, screen: &Screen, a: i32, d: i32, top: i32) {
    let (w, h) = (screen.width_px as i32, screen.height_px as i32);
    // a picture: its region, y its top
    if let Item::Picture { x, y, w: pw, h: ph, .. } = *it {
        if x as i32 + pw as i32 > w || y as i32 + ph as i32 > h {
            panic!("check: an item lies outside the screen");
        }
        if (y as i32) < top {
            panic!("check: an item reaches into the status row");
        }
        return;
    }
    let x = match *it {
        Item::Label { x, .. }
        | Item::Text { x, .. }
        | Item::Icon { x, .. }
        | Item::Button { x, .. }
        | Item::Check { x, .. }
        | Item::Radio { x, .. }
        | Item::Option { x, .. }
        | Item::Number { x, .. }
        | Item::Char { x, .. }
        | Item::Bar { x, .. }
        | Item::Scroll { x, .. }
        | Item::Choose { x, .. }
        | Item::ListLine { x, .. }
        | Item::ListChoose { x, .. } => x as i32,
        Item::Picture { .. } => return,
    };
    let y = it.y() as i32;
    if x >= w || y > h {
        panic!("check: an item lies outside the screen");
    }
    // the top: of the glyphs, or of the bar of a field, its padding above
    let (bar_top, bar_h) = bar_rows(y, a, d);
    let up = if it.selectable() { bar_top } else { y - a };
    if up < 0 {
        panic!("check: an item lies outside the screen");
    }
    if up < top {
        panic!("check: an item reaches into the status row");
    }
    match *it {
        Item::Scroll { visible, rows, .. } => {
            if visible == 0 {
                panic!("check: a scroll group shows no rows");
            }
            if bar_top + bar_h + (visible as i32 - 1) * pitch(a, d) > h {
                panic!("check: the rows of a scroll group do not fit on the screen");
            }
            if let Rows::Choice { options, .. } = rows {
                choice(options);
            }
            if let Rows::Items(r) = rows {
                if r.is_empty() {
                    panic!("check: a scroll group without rows");
                }
                let mut i = 0;
                while i < r.len() {
                    if let Item::Picture { .. } = r[i] {
                        panic!("check: a picture in a scroll group");
                    }
                    values(&r[i]);
                    i += 1;
                }
            }
        }
        _ => values(it),
    }
}

/// The values of a field, at the top or a row of a scroll group: a number,
/// min ..= max within its format; a bar on its grid; a choice, its options.
const fn values<A: App>(it: &Item<A>) {
    match *it {
        Item::Number { min, max, step, format, .. } => {
            if min > max {
                panic!("check: min greater than max");
            }
            if matches!(format, Format::Hex) && min < 0 {
                panic!("check: a hexadecimal number below 0");
            }
            if step == 0 {
                panic!("check: a number needs step above 0");
            }
            if (max as i32 - min as i32) % step as i32 != 0 {
                panic!("check: a number's max off its grid: min + a multiple of step");
            }
        }
        Item::Bar { .. } => bar(it),
        Item::Option { options, .. } | Item::Choose { options, .. } => choice(options),
        _ => {}
    }
}

/// A choice: an option at least, at most 256, its index a byte.
const fn choice(options: &[&str]) {
    if options.is_empty() {
        panic!("check: a choice without options");
    }
    if options.len() > 256 {
        panic!("check: a choice of more than 256 options (its index a byte)");
    }
}

/// The left and right edges of what an item draws, its texts and its bar,
/// within the screen: as draw_item() of menu.rs lays them out, without the
/// padding of the bar. Texts from the state are not known: they count
/// nothing.
const fn edges<A: App>(it: &Item<A>, font: &Font, icons: &Font, screen: &Screen) {
    let (l, r) = extent(it, font, icons, screen.width_px as i32);
    if l < 0 {
        panic!("check: an item runs past the left edge");
    }
    if r > screen.width_px as i32 {
        panic!("check: an item runs past the right edge");
    }
}

/// A bar: min ..= max, max and step above 0, max on the grid min, min +
/// step, ... (the menu draws and steps the value on that grid).
const fn bar<A: App>(it: &Item<A>) {
    if let Item::Bar { min, max, step, .. } = *it {
        if min > max {
            panic!("check: min greater than max");
        }
        if min < 0 {
            panic!("check: a bar below 0");
        }
        if max == 0 || step == 0 {
            panic!("check: a bar needs max and step above 0");
        }
        if (max as i32 - min as i32) % step as i32 != 0 {
            panic!("check: a bar's max off its grid: min + a multiple of step");
        }
    }
}

/// Also the horizontal reach of a field for a tap (menu.rs): by the layout
/// of the item, with the widest of its texts in the forms; a scroll group,
/// all its rows.
pub(crate) const fn extent<A: App>(it: &Item<A>, font: &Font, icons: &Font, sw: i32) -> (i32, i32) {
    match *it {
        Item::Scroll { x, rows, .. } => match rows {
            Rows::Items(r) => {
                let (mut l, mut rr) = (x as i32, x as i32);
                let mut i = 0;
                while i < r.len() {
                    let (a, b) = extent(&r[i], font, icons, sw);
                    l = if a < l { a } else { l };
                    rr = max(rr, b);
                    i += 1;
                }
                (l, rr)
            }
            Rows::Choice { options, .. } => layout::control(x as i32, widest(font, options), font).reach,
            Rows::List(_) => layout::control(x as i32, 0, font).reach,
        },
        _ => layout::layout(it, font, sw, known_width(it, font, icons)).reach,
    }
}

/// The width of the widest text an item shows that the forms know: its
/// text, its options; a text of the state counts nothing.
const fn known_width<A: App>(it: &Item<A>, font: &Font, icons: &Font) -> i32 {
    match *it {
        Item::Label { text, .. } | Item::Button { text, .. } | Item::Check { text, .. } | Item::Radio { text, .. } => font.text_width(text),
        Item::Text { label, .. } => font.text_width(label),
        Item::Icon { icons: s, .. } => icons.widest_glyph(s),
        Item::Option { options, .. } | Item::Choose { options, .. } => widest(font, options),
        _ => 0,
    }
}

/*=== the tiles ===*/

/// An item on the grid of tiles: x a multiple of 8, as the colours are
/// given by tiles of 8 x 8 pixels (roles.rs). Not a number (right-aligned:
/// its x from its digits), a centred button (x its middle), an icon (mui_2bpp's
/// demo, a reference, has its icons at 28 + 24 k; status_tiles() checks
/// they share no tile); the rows of a scroll group each.
const fn grid<A: App>(it: &Item<A>) {
    let x = match *it {
        Item::Number { .. } | Item::Icon { .. } | Item::Button { width: Width::Min, .. } | Item::Picture { .. } => return,
        Item::Scroll { x, rows, .. } => {
            if let Rows::Items(r) = rows {
                let mut i = 0;
                while i < r.len() {
                    grid(&r[i]);
                    i += 1;
                }
            }
            x
        }
        Item::Label { x, .. }
        | Item::Text { x, .. }
        | Item::Button { x, .. }
        | Item::Check { x, .. }
        | Item::Radio { x, .. }
        | Item::Option { x, .. }
        | Item::Char { x, .. }
        | Item::Bar { x, .. }
        | Item::Choose { x, .. }
        | Item::ListLine { x, .. }
        | Item::ListChoose { x, .. } => x,
    };
    if x % 8 != 0 {
        panic!("check: an item off the grid of tiles: x a multiple of 8 (a number, a centred button and an icon excepted)");
    }
}

/// Tiles: columns c0..c1, rows r0..r1, the ends excluded.
type Tiles = (i32, i32, i32, i32);

const fn meet(p: Tiles, q: Tiles) -> bool {
    p.0 < q.1 && q.0 < p.1 && p.2 < q.3 && q.2 < p.3
}

/// The tiles of an item: what it draws in (its ink: its texts and glyphs),
/// and, of a field, what it colours: the tiles of its bar (the focus, the
/// edit, a button), rounded out as roles::mark_bar() does, and a tile more
/// at each side for the rounded corners; of a scroll group, the bars of all
/// its rows shown.
const fn tiles<A: App>(it: &Item<A>, font: &Font, icons: &Font, s: &Screen) -> (Tiles, Option<Tiles>) {
    let (a, d) = (font.ascent(), font.descent());
    let (sw, sh) = (s.width_px as i32, s.height_px as i32);
    // a picture: the tiles of its region, no bar
    if let Item::Picture { x, y, w, h, .. } = *it {
        let (x, y) = (x as i32, y as i32);
        return ((x / 8, (x + w as i32 + 7) / 8, y / 8, (y + h as i32 + 7) / 8), None);
    }
    let (l, r) = extent(it, font, icons, sw);
    let y = it.y() as i32;
    // the rows below the first, of a scroll group
    let more = match *it {
        Item::Scroll { visible, .. } => (visible as i32 - 1) * pitch(a, d),
        _ => 0,
    };
    let ink = (l / 8, (r + 7) / 8, (y - a) / 8, (y + more + d + 7) / 8);
    if !(it.selectable() || matches!(*it, Item::Scroll { rows: Rows::List(_), .. })) {
        return (ink, None);
    }
    // the padding of the bar left and right, by the layout: 1; a
    // full-width button's bar from the edge of the screen
    let ph = match layout::layout(it, font, sw, 0).bar {
        Some((_, _, ph)) => ph,
        None => 1,
    };
    let (mut c0, mut c1) = crate::roles::tile_span(l - ph, r - l + 2 * ph, sw);
    let (top, h) = bar_rows(y, a, d);
    let (r0, r1) = crate::roles::tile_span(top, h + more, sh);
    if r1 - r0 >= 2 {
        if c0 > 0 {
            c0 -= 1;
        }
        if c1 < sw / 8 {
            c1 += 1;
        }
    }
    (ink, Some((c0, c1, r0, r1)))
}

/// Each item of the status row in tiles of its own: an icon can then be
/// coloured or flashed alone, by its tiles (an icon is 20 pixels wide: 24
/// apart, x a multiple of 8, its three tiles).
const fn status_tiles<A: App>(items: &[Item<A>], font: &Font, icons: &Font, s: &Screen) {
    let mut i = 0;
    while i < items.len() {
        let (p, _) = tiles(&items[i], font, icons, s);
        let mut j = i + 1;
        while j < items.len() {
            let (q, _) = tiles(&items[j], font, icons, s);
            // the same row: the columns decide
            if p.0 < q.1 && q.0 < p.1 {
                panic!("check: two items of the status row share a tile (icons 24 pixels apart)");
            }
            j += 1;
        }
        i += 1;
    }
}

/// A button whose bar always shows, in the button colour.
const fn always<A: App>(it: &Item<A>) -> bool {
    matches!(*it, Item::Button { width: Width::Min, .. })
}

/// No item draws in the tiles a field colours: with the focus on the field
/// they take its colours, and the item with them. Two fields may share the
/// tiles of their corners: one has the focus at a time. Two buttons whose
/// bars always show may not.
const fn own_tiles<A: App>(items: &[Item<A>], font: &Font, icons: &Font, s: &Screen) {
    let mut i = 0;
    while i < items.len() {
        let (pi, pb) = tiles(&items[i], font, icons, s);
        let mut j = i + 1;
        while j < items.len() {
            let (qi, qb) = tiles(&items[j], font, icons, s);
            let mut hit = false;
            if let Some(b) = pb {
                hit |= meet(b, qi);
            }
            if let Some(b) = qb {
                hit |= meet(b, pi);
            }
            if let (Some(p), Some(q)) = (pb, qb) {
                hit |= always(&items[i]) && always(&items[j]) && meet(p, q);
            }
            if hit {
                panic!("check: an item reaches into the tiles of a field (its bar, and a tile at each side for the corners)");
            }
            j += 1;
        }
        i += 1;
    }
}

const fn widest(font: &Font, texts: &[&str]) -> i32 {
    let (mut i, mut w) = (0, 0);
    while i < texts.len() {
        w = max(w, font.text_width(texts[i]));
        i += 1;
    }
    w
}

const fn max(a: i32, b: i32) -> i32 {
    if a > b { a } else { b }
}

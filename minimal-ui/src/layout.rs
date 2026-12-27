// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The layout of an item: where its text and its bar lie, as mui_u8g2.c
//! lays out its fields. draw_item() (menu.rs) draws by it, check() checks
//! by it, a tap reaches by it: one description, at compile time and at run
//! time (const fn).

use crate::font::Font;
use crate::ui::{App, Format, Item, Width};

/// the padding of a bar above and below the text (MUI_U8G2_V_PADDING)
pub(crate) const V_PADDING: i32 = 1;
/// between a checkbox or a radio button and its text
pub(crate) const CONTROL_GAP: i32 = 8;
/// between a bar field and its focus
pub(crate) const BAR_MARGIN: i32 = 6;

/// The bar of a line with baseline y, of a font of ascent a and descent d:
/// its top and its height, the padding above and below.
pub(crate) const fn bar_rows(y: i32, a: i32, d: i32) -> (i32, i32) {
    (y - a - V_PADDING, a + d + 2 * V_PADDING)
}

/// The rows of a scroll group: one bar apart, in whole tiles.
pub(crate) const fn pitch(a: i32, d: i32) -> i32 {
    (a + d + 2 * V_PADDING + 7) / 8 * 8
}

/// Where an item draws.
#[derive(Clone, Copy)]
pub(crate) struct Layout {
    /// the pen of the text, on the baseline; of a bar field, of its value
    pub text_x: i32,
    /// the bar of a field: its left, its width, the padding left and right
    pub bar: Option<(i32, i32, i32)>,
    /// the track of a bar field: its left and its width
    pub track: (i32, i32),
    /// the left and right edges of the text and the bar, without the padding
    pub reach: (i32, i32),
}

/// A text at x, tw wide, without a bar.
const fn text(x: i32, tw: i32) -> Layout {
    Layout { text_x: x, bar: None, track: (0, 0), reach: (x, x + tw) }
}

/// A text at text_x and a bar from x, w wide, padding ph.
const fn field(text_x: i32, x: i32, w: i32, ph: i32) -> Layout {
    Layout { text_x, bar: Some((x, w, ph)), track: (0, 0), reach: (x, x + w) }
}

/// A checkbox or a radio button at x with a text tw wide: the box of the
/// ascent, the gap, the text; its bar over them.
pub(crate) const fn control(x: i32, tw: i32, font: &Font) -> Layout {
    let a = font.ascent();
    field(x + a + CONTROL_GAP, x, if tw == 0 { a } else { a + CONTROL_GAP + tw }, 1)
}

/// The layout of an item. tw: the width of the text it shows; drawn, of
/// the text itself; checked, of the widest known (a text of the state: 0).
/// A scroll group: its rows, each laid out on its own.
pub(crate) const fn layout<A: App>(it: &Item<A>, font: &Font, sw: i32, tw: i32) -> Layout {
    match *it {
        // a picture: its region checked by check(), its tiles by tiles()
        Item::Label { x, .. } | Item::Text { x, .. } | Item::Icon { x, .. } | Item::Scroll { x, .. } | Item::Picture { x, .. } => {
            text(x as i32, tw)
        }
        // across the screen, x from both edges; the bar from the edge
        Item::Button { x, width: Width::Full, .. } => {
            let x = x as i32;
            field(x, x, max(tw, sw - 2 * x), x)
        }
        // as wide as the text, centred on x
        Item::Button { x, width: Width::Min, .. } => {
            let l = x as i32 - (tw + 1) / 2;
            field(l, l, tw, 1)
        }
        Item::Check { x, .. } | Item::Radio { x, .. } => control(x as i32, tw, font),
        // the text at the right of width
        Item::Option { x, width, .. } | Item::ListLine { x, width, .. } => {
            let (x, w) = (x as i32, width as i32);
            field(if tw < w { x + w - tw } else { x }, x, max(tw, w), 1)
        }
        // as wide as the widest value, and a pixel; a plain decimal at the
        // right
        Item::Number { x, min, max: mx, format, .. } => {
            let x = x as i32;
            let w = max(tw, font.text_width(number_wide(min, mx, format)) + 1);
            let right = matches!(format, Format::Decimal) && tw < w;
            field(if right { x + w - 1 - tw } else { x }, x, w, 1)
        }
        Item::Char { x, .. } => {
            let x = x as i32;
            field(x, x, max(tw, font.max_advance() as i32), 1)
        }
        Item::Choose { x, .. } | Item::ListChoose { x, .. } => {
            let x = x as i32;
            field(x, x, tw, 1)
        }
        // the track inside the margin, the value after it, a pixel more
        Item::Bar { x, max: mx, width, scale, value, .. } => {
            let x = x as i32;
            let sh = match scale {
                2 => 1,
                4 => 2,
                _ => 0,
            };
            let tx = x + BAR_MARGIN;
            let track = ((if width == 0 { mx as i32 } else { width as i32 }) << sh) + 2;
            let mut w = track;
            if value {
                w += 2 + font.text_width(digits(mx)) + 1;
            }
            let mut l = field(tx + track + 2, x, w + 2 * BAR_MARGIN, 1);
            l.track = (tx, track);
            l
        }
    }
}

/// The digits of 0 ..= max, the widest: "9", "99", ... "99999".
pub(crate) const fn digits(max: i16) -> &'static str {
    if max < 10 {
        "9"
    } else if max < 100 {
        "99"
    } else if max < 1000 {
        "999"
    } else if max < 10000 {
        "9999"
    } else {
        "99999"
    }
}

/// The widest value of a number, in its format: as many digits as min and
/// max have, with a sign if min is below 0 (a plain decimal of 0 and above
/// has none, but keeps its place: the wider of + and -); hexadecimal, as
/// many as max has.
pub(crate) const fn number_wide(min: i16, max: i16, format: Format) -> &'static str {
    match format {
        Format::Decimal | Format::Padded if min >= 0 => digits(max),
        Format::Decimal | Format::Padded => {
            if big(min, max, 10000) {
                "+99999"
            } else if big(min, max, 1000) {
                "+9999"
            } else if big(min, max, 100) {
                "+999"
            } else if big(min, max, 10) {
                "+99"
            } else {
                "+9"
            }
        }
        Format::Hex => {
            if max < 16 {
                "F"
            } else if max < 0x100 {
                "FF"
            } else if max < 0x1000 {
                "FFF"
            } else {
                "FFFF"
            }
        }
    }
}

/// A signed number needs the digits of l: min or max reach it.
const fn big(min: i16, max: i16, l: i16) -> bool {
    max >= l || max <= -l || min >= l || min <= -l
}

const fn max(a: i32, b: i32) -> i32 {
    if a > b { a } else { b }
}

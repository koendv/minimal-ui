// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The items of a form drawn, the same at every depth: what each shows,
//! its text, its value, its control, its bar, by the layout; the drawing
//! itself by a painter (Paint), the depth's.

use super::{bar_value, char_byte, list_index};
use crate::font::{Font, Glyph};
use crate::fonts;
use crate::layout::{self, Layout, bar_rows};
use crate::roles;
use crate::ui::{App, Base, Format, Item, Rows, Width, number};
use core::fmt::Write;

/// What the items draw with, the depth's: at 2 bpp the canvas and the
/// tile map (tiles.rs).
pub(super) trait Paint {
    /// The width of the screen in pixels.
    fn width(&self) -> i32;
    /// A glyph with its pen at x on the baseline y. bar: the bar beneath,
    /// by its role (roles::INVERTED, roles::EDIT), drawn before; none: the
    /// zone. The same bar for text, control and slider.
    fn glyph(&mut self, x: i32, y: i32, g: &Glyph, bar: Option<u8>);
    /// A text with its pen at x on the baseline y; characters not in the
    /// font left out.
    fn text(&mut self, font: Font, x: i32, y: i32, s: &str, bar: Option<u8>);
    /// Glyph cp of font centred in the box x .. x+w-1, y-w .. y-1: a
    /// checkbox, a radio button, a mark of a scroll group.
    fn control(&mut self, font: Font, x: i32, y: i32, w: i32, cp: u32, bar: Option<u8>);
    /// The bar of a field, x .. x+w-1, y .. y+h-1, of a role: the focus
    /// (roles::INVERTED), the edit (roles::EDIT), a button (roles::BUTTON);
    /// drawn before what lies on it.
    fn bar(&mut self, x: i32, y: i32, w: i32, h: i32, role: u8);
    /// A slider: its track x .. x+w-1, y .. y+h-1, the indicator from x,
    /// fill wide.
    fn slider(&mut self, x: i32, y: i32, w: i32, h: i32, fill: i32, bar: Option<u8>);
}

// the flags of a bar, as u8g2_DrawButtonFrame()
const BTN_BW1: u8 = 0x01;
const BTN_INV: u8 = 0x20;
const BTN_XFRAME: u8 = 0x80;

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

/// A text the state writes, drawn as it comes, from x, by the painter;
/// without one, only measured: its run.
struct Pen<'a, P> {
    c: Option<&'a mut P>,
    font: Font,
    /// the bar beneath the text, as Paint::glyph()
    bar: Option<u8>,
    x: i32,
    y: i32,
    run: Run,
    /// something written
    any: bool,
}

impl<P: Paint> Pen<'_, P> {
    /// A pen that measures.
    fn measure(font: Font) -> Self {
        Pen { c: None, font, bar: None, x: 0, y: 0, run: Run::default(), any: false }
    }
}

impl<P: Paint> Write for Pen<'_, P> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for ch in s.chars() {
            if let Some(g) = self.font.glyph(ch as u32) {
                if let Some(c) = self.c.as_deref_mut() {
                    c.glyph(self.x + self.run.pen, self.y, &g, self.bar);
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

/// The pen at x, y, on bar: write; the width of the text, whether
/// anything was written.
fn draw_written<P: Paint>(c: &mut P, font: Font, x: i32, y: i32, bar: Option<u8>, write: &mut Text) -> (i32, bool) {
    let mut pen = Pen { c: Some(c), font, bar, x, y, run: Run::default(), any: false };
    write(&mut pen);
    (pen.run.end, pen.any)
}

/// The width of what write writes, measured.
fn measured<P: Paint>(font: Font, write: &mut Text) -> i32 {
    let mut m = Pen::<P>::measure(font);
    write(&mut m);
    m.run.end
}

/// What the items read of the menu's state.
pub(super) struct Ctx {
    pub(super) font: Font,
    pub(super) icons: Font,
    pub(super) focus: Option<usize>,
    pub(super) is_mud: bool,
    pub(super) row: u16,
    pub(super) top: u16,
    pub(super) pitch: u16,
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
/// layout has it. The bar beneath the text, as Paint::glyph(): the focus,
/// the edit; none for a button, its text on the zone.
fn bar<P: Paint>(c: &mut P, font: Font, l: &Layout, y: i32, flags: u8) -> Option<u8> {
    let (x, w, ph) = l.bar?;
    let role = if flags & BTN_INV != 0 {
        if flags & BTN_XFRAME != 0 { roles::EDIT } else { roles::INVERTED }
    } else if flags & 7 != 0 {
        roles::BUTTON
    } else {
        return None;
    };
    let (top, h) = bar_rows(y, font.ascent(), font.descent());
    c.bar(x - ph, top, w + 2 * ph, h, role);
    if role == roles::BUTTON { None } else { Some(role) }
}

/// A text of the forms, as a writer.
fn written(text: &str) -> impl FnMut(&mut dyn Write) + '_ {
    move |w| {
        let _ = w.write_str(text);
    }
}

/// A field: its text, written by write at the pen of the layout, and its
/// bar, as wide as the text. The text written twice: measured, for the
/// bar and the text's place (a centred button, a text at the right of its
/// field), then drawn on the bar.
fn field<A: App, P: Paint>(c: &mut P, font: Font, item: &Item<A>, y: i32, flags: u8, write: &mut Text) {
    let l = layout::layout(item, &font, c.width(), measured::<P>(font, write));
    let on = bar(c, font, &l, y, flags);
    draw_written(c, font, l.text_x, y, on, write);
}

/// A checkbox or a radio button: the glyph of the controls font in a box
/// of the ascent, its text after a gap, and its bar.
fn control<P: Paint>(c: &mut P, font: Font, x: i32, y: i32, cp: u32, focus: bool, write: &mut Text) {
    let w = measured::<P>(font, write);
    let on = bar(c, font, &layout::control(x, w, &font), y, if focus { BTN_INV } else { 0 });
    c.control(fonts::CONTROLS, x, y, font.ascent(), cp, on);
    let tx = layout::control(x, 0, &font).text_x;
    draw_written(c, font, tx, y, on, write);
}

pub(super) fn draw_item<A: App, P: Paint>(c: &mut P, ctx: &Ctx, item: &Item<A>, focus: bool, state: &mut A) {
    let font = ctx.font;
    let sw = c.width();
    let y = item.y() as i32;
    let flags = pi_flags(focus, ctx.is_mud);
    match *item {
        Item::Label { x, text, .. } => {
            c.text(font, x as i32, y, text, None);
        }
        // drawn by the strip (App::draw); at 2 bpp nothing
        Item::Picture { .. } => {}
        Item::Text { x, label, id, .. } => {
            // the value after the label and a space; the label only with a
            // value
            let x = x as i32;
            let mut m = Pen::<P>::measure(font);
            if !label.is_empty() {
                let _ = m.write_str(label);
                let _ = m.write_str(" ");
            }
            let vx = x + m.run.pen;
            let (_, any) = draw_written(c, font, vx, y, None, &mut |w| state.text(id, w));
            if any {
                c.text(font, x, y, label, None);
            }
        }
        Item::Icon { x, id, icons, .. } => {
            let n = state.level(id) as usize;
            if let Some(ch) = icons.chars().nth(n) {
                let mut b = [0u8; 4];
                c.text(ctx.icons, x as i32, y, ch.encode_utf8(&mut b), None);
            }
        }
        Item::Button { text, width, .. } => {
            // a button of the width of its text: its bar always shows
            let flags = if width == Width::Min { BTN_BW1 | flags } else { flags };
            field(c, font, item, y, flags, &mut written(text));
        }
        Item::Check { x, id, text, .. } => {
            let cp = if *state.flag(id) { fonts::CHECKBOX_ON } else { fonts::CHECKBOX_OFF };
            control(c, font, x as i32, y, cp, focus, &mut written(text));
        }
        Item::Radio { x, id, value, text, .. } => {
            let cp = if *state.sel(id) == value { fonts::RADIO_ON } else { fonts::RADIO_OFF };
            control(c, font, x as i32, y, cp, focus, &mut written(text));
        }
        Item::Option { id, options, .. } | Item::Choose { id, options, .. } => {
            // past the options: the first shown, the state left
            let v = *state.sel(id) as usize;
            let text = options.get(v).or(options.first()).copied().unwrap_or("");
            field(c, font, item, y, flags, &mut written(text));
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
                    Rows::Items(r) => draw_item(c, ctx, &r[k].with_y(ry), f, state),
                    Rows::Choice { id, options } => {
                        let cp = if *state.sel(id) as usize == k { fonts::RADIO_ON } else { fonts::RADIO_OFF };
                        control(c, font, x as i32, ry as i32, cp, f, &mut written(options[k]));
                    }
                    Rows::List(id) => {
                        let cp = if *state.list_sel(id) as usize == k { fonts::RADIO_ON } else { fonts::RADIO_OFF };
                        control(c, font, x as i32, ry as i32, cp, f, &mut |w| state.list_text(id, k as u16, w));
                    }
                }
            }
            // the marks: more rows above, below
            let a = font.ascent();
            if ctx.top > 0 {
                c.control(fonts::CONTROLS, sw - a - 4, y as i32, a, fonts::MORE_ABOVE, None);
            }
            if end < n {
                let last = y + (end as u16 - 1 - ctx.top) * ctx.pitch;
                c.control(fonts::CONTROLS, sw - a - 4, last as i32, a, fonts::MORE_BELOW, None);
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
            field(c, font, item, y, flags, &mut text);
        }
        Item::Number { id, min, max, format, .. } => {
            // the digits of the widest value
            let cnt = layout::number_wide(min, max, format).len();
            // out of min ..= max: shown at the nearer end, the state left
            let v = (*state.num(id)).min(max).max(min);
            field(c, font, item, y, flags, &mut |w| {
                let mut buf = [0; 10];
                let _ = match format {
                    Format::Decimal => {
                        if v < 0 {
                            let _ = w.write_str("-");
                        }
                        w.write_str(number(v.unsigned_abs() as u32, Base::Dec, 1, &mut buf))
                    }
                    Format::Padded if min >= 0 => w.write_str(number(v as u32, Base::Dec, cnt, &mut buf)),
                    // the sign apart
                    Format::Padded => {
                        let _ = w.write_str(if v < 0 { "-" } else { "+" });
                        w.write_str(number(v.unsigned_abs() as u32, Base::Dec, cnt - 1, &mut buf))
                    }
                    Format::Hex => w.write_str(number(v as u32, Base::Hex, cnt, &mut buf)),
                };
            });
        }
        Item::Char { id, .. } => {
            // not a character of the field: the next one shown, the state left
            let mut v = char_byte(*state.num(id));
            while !(v == b' ' || v.is_ascii_alphanumeric()) {
                v = v.wrapping_add(1);
            }
            let s = [v];
            let text = core::str::from_utf8(&s).unwrap_or(" ");
            field(c, font, item, y, flags, &mut written(text));
        }
        Item::Bar { id, min, max, step, value, .. } => {
            // the grid value nearest the state, the state left
            let v = bar_value(*state.num(id), min, max, step, 0, false);
            let l = layout::layout(item, &font, sw, 0);
            let (x, w) = l.track;
            let height = font.ascent() * 2 / 3;
            // the indicator: the value of max on the track, inside its edges
            let val = (v as i32 * (w - 2)).checked_div(max as i32).unwrap_or(0);
            let on = bar(c, font, &l, y, flags);
            c.slider(x, y - height, w, height, val + 2, on);
            if value {
                let cnt = layout::digits(max).len();
                draw_written(c, font, l.text_x, y, on, &mut |w| {
                    let _ = w.write_str(number(v as u32, Base::Dec, cnt, &mut [0; 10]));
                });
            }
        }
    }
}

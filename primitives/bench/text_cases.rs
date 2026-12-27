// The cases of the bench of text (step 2 of the port, CLUT-ENGINE-PLAN.md),
// for the Nucleo (ffi/src/lib.rs, rs_text_step) and the Sunton
// (bench/sunton): included by both, after the font (TEXT, sunton/src/
// menu_font.rs, 24 pixels). A frame of 240 x 240.
//
// Cases, `TEXT_CASES` of them:
//  0  one line across the screen, "The quick brown fox", 227 pixels wide,
//     the pen at x 6, the baseline 120
//  1  the menu: 7 rows of 32 pixels, the baselines 27 + 32 k; a label at x
//     8 in one ink, a value ending at x 232 in another
// The old: minimal-ui's `Canvas` at 2 bpp, the same texts, the levels into
// a bitmap of 240 x 240 at 2 bpp (14400 bytes).

use minimal_draw::ink::{Frame, Ink};

pub const TEXT_CASES: usize = 2;

const LINE: &str = "The quick brown fox";
const LABELS: [&str; 7] = ["Backlight", "Brightness", "Language", "Sleep", "Baud rate", "Stop bits", "Version"];
const VALUES: [&str; 7] = ["On", "75 %", "English", "Off", "115200", "1", "1.0.2"];
/// The pens of the values: 232 less each value's width.
const VALUE_X: [i32; 7] = [201, 179, 151, 197, 154, 220, 179];

const LABEL_INK: Ink = Ink::aa(1);
const VALUE_INK: Ink = Ink::aa(4);

#[inline(never)]
pub fn old(c: usize, fb: &mut [u8]) {
    use minimal_ui::{Canvas, Font, Screen};
    let font = Font(&TEXT);
    let mut cv = Canvas::new(&mut fb[..240 * 240 / 4], &Screen::MUI_2BPP, 0, 0, 30);
    if c == 0 {
        cv.draw_text(font, 6, 120, LINE);
    } else {
        for k in 0..7 {
            cv.draw_text(font, 8, 27 + 32 * k as i32, LABELS[k]);
            cv.draw_text(font, VALUE_X[k], 27 + 32 * k as i32, VALUES[k]);
        }
    }
}

#[inline(never)]
pub fn new<const BPP: u32>(c: usize, fb: &mut [u8]) {
    use minimal_draw::font::Font;
    use minimal_draw::text::text;
    let font = Font(&TEXT);
    let mut f = Frame::<BPP, 240, 240>::new(fb);
    if c == 0 {
        text(&mut f, font, 6, 120, LINE, &LABEL_INK);
    } else {
        for k in 0..7 {
            text(&mut f, font, 8, 27 + 32 * k as i32, LABELS[k], &LABEL_INK);
            text(&mut f, font, VALUE_X[k], 27 + 32 * k as i32, VALUES[k], &VALUE_INK);
        }
    }
}

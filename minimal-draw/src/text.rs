//! Text: the glyphs of a [`Font`], 2 bits a pixel, their levels 1 to 3 the
//! levels of an ink, into a [`Frame`] at 2, 4 or 8 bpp, a whole screen or a
//! strip. Within the ink the higher level; between inks the last write; a
//! solid ink draws levels 2 and 3, aliased text. Clipped at the frame.

use crate::font::{Font, Glyph, decode};
use crate::ink::{Frame, Ink, put_level};

/// Glyph `g`, the pen at `x` on the baseline `y`, in `ink`. At 4 bpp a
/// byte read and written once for its two pixels.
#[allow(clippy::needless_range_loop)]
pub fn glyph<const BPP: u32, const W: usize, const H: usize>(f: &mut Frame<'_, BPP, W, H>, x: i32, y: i32, g: &Glyph, ink: &Ink) {
    let w = g.w as i32;
    let (left, top) = (x + g.x as i32, y - g.y as i32);
    // the glyph's columns j0..j1 and rows i0..i1 inside the frame
    let j0 = (-left).max(0);
    let j1 = w.min(W as i32 - left);
    let i0 = (f.y0() - top).max(0);
    let i1 = (g.h as i32).min(f.y0() + H as i32 - top);
    if j0 >= j1 || i0 >= i1 {
        return;
    }
    // the level of the glyph's first pixel in the frame
    let mut k = (i0 * w + j0) as usize;
    for i in i0..i1 {
        let Some(row) = f.row(top + i) else { return };
        let mut kk = k;
        if BPP == 2 {
            // a pixel a step, by the rule of the ink
            for c in left + j0..left + j1 {
                let v = g.level(kk);
                kk += 1;
                if v != 0 {
                    put_level::<2>(row, c, v, ink);
                }
            }
        } else if BPP == 8 {
            for c in (left + j0) as usize..(left + j1) as usize {
                let v = g.level(kk);
                kk += 1;
                if v != 0
                    && let Some(n) = ink.index(v, row[c])
                {
                    row[c] = n;
                }
            }
        } else {
            let (mut c, end) = (left + j0, left + j1);
            while c < end {
                let b = (c >> 1) as usize;
                let mut p = row[b];
                if c & 1 == 0 {
                    let v = g.level(kk);
                    kk += 1;
                    c += 1;
                    if v != 0
                        && let Some(n) = ink.index(v, p >> 4)
                    {
                        p = (p & 0x0F) | n << 4;
                    }
                }
                if c < end {
                    let v = g.level(kk);
                    kk += 1;
                    c += 1;
                    if v != 0
                        && let Some(n) = ink.index(v, p & 0x0F)
                    {
                        p = (p & 0xF0) | (n & 0x0F);
                    }
                }
                row[b] = p;
            }
        }
        k += w as usize;
    }
}

/// Text `s`, UTF-8, the pen at `x` on the baseline `y`, in `ink`; the
/// advance. Characters not in the font are left out.
pub fn text<const BPP: u32, const W: usize, const H: usize>(
    f: &mut Frame<'_, BPP, W, H>,
    font: Font,
    x: i32,
    y: i32,
    s: &str,
    ink: &Ink,
) -> i32 {
    let b = s.as_bytes();
    let (mut i, mut xx) = (0, x);
    while i < b.len() {
        let (cp, n) = decode(b, i);
        i += n;
        if let Some(g) = font.glyph(cp) {
            glyph(f, xx, y, &g, ink);
            xx += g.advance as i32;
        }
    }
    xx - x
}

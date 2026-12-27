//! The pixel writes at 2 bpp: the code stored, `!index & 3`, four pixels
//! a byte, the first in the high bits; the runs against the pixel writes;
//! every shape and text the same indices at 2, 4 and 8 bpp, in the text ink
//! `Ink::aa(0)` and a solid ink, the whole frame and strips. `cargo test`.
use minimal_draw::arc::Arc;
use minimal_draw::font::Font;
use minimal_draw::ink::{Frame, Ink, fill, get, put, put_level, raise, row_bytes, width};
use minimal_draw::line::Line;
use minimal_draw::rbox::{Corner, RoundBox};
use minimal_draw::slab::{Cut, Slab};
use minimal_draw::text::text;

include!("../../primitives/bench/sunton/src/menu_font.rs");
const FONT: Font = Font(&TEXT);

const AA: Ink = Ink::aa(0);
const SOLID: Ink = Ink::solid(0);

struct Rng(u32);
impl Rng {
    fn next(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) % n
    }
}

#[test]
fn sizes() {
    assert_eq!(row_bytes::<2>(240), 60);
    assert_eq!(row_bytes::<2>(7), 2);
    assert_eq!(width::<2>(60), 240);
}

/// The first pixel in the high bits; the code the index inverted; the
/// index read back.
#[test]
fn code_and_order() {
    let mut row = [0u8; 1];
    for (x, i) in [0u8, 1, 2, 3].into_iter().enumerate() {
        put::<2>(&mut row, x as i32, i);
    }
    // codes 3, 2, 1, 0
    assert_eq!(row, [0b11_10_01_00]);
    assert_eq!((0..4).map(|x| get::<2>(&row, x)).collect::<Vec<_>>(), [0, 1, 2, 3]);
    // a zeroed row the background, index 3
    assert_eq!(get::<2>(&[0u8], 2), 3);
    // a write keeps the other pixels of its byte
    let mut row = [0b00_00_00_00u8];
    put::<2>(&mut row, 2, 0);
    assert_eq!(row, [0b00_00_11_00]);
    // the high bits of an index dropped
    put::<2>(&mut row, 0, 64);
    assert_eq!(get::<2>(&row, 0), 0);
}

/// Off the row: nothing written, no panic.
#[test]
fn clipped() {
    let mut row = [0x5Au8; 3];
    for x in [i32::MIN, -2, -1, 12, 13, 1000, i32::MAX] {
        put::<2>(&mut row, x, 0);
        fill::<2>(&mut row, x, x, &SOLID);
        raise::<2>(&mut row, x, x, 2, &AA);
        put_level::<2>(&mut row, x, 1, &AA);
    }
    assert_eq!(row, [0x5A; 3]);
}

/// `fill` and `raise` against `put_level` pixel by pixel, on random rows,
/// every start and end, levels and inks.
#[test]
fn runs_as_pixels() {
    let mut r = Rng(7);
    for _ in 0..4000 {
        let n = 1 + r.next(5) as usize;
        let init: Vec<u8> = (0..n).map(|_| r.next(256) as u8).collect();
        let w = 4 * n as i32;
        let (a, b) = (r.next(w as u32 + 4) as i32 - 2, r.next(w as u32 + 4) as i32 - 2);
        let level = r.next(4) as u8;
        let ink = if r.next(2) == 0 { AA } else { SOLID };
        let mut want = init.clone();
        for x in a..=b {
            put_level::<2>(&mut want, x, if level == 0 { 3 } else { level }, &ink);
        }
        let mut got = init.clone();
        if level == 0 {
            fill::<2>(&mut got, a, b, &ink);
        } else {
            raise::<2>(&mut got, a, b, level, &ink);
        }
        assert_eq!(got, want, "a {a} b {b} level {level} {ink:?} init {init:02x?}");
    }
}

/// `vfill` and `vraise` against `put_level` pixel by pixel.
#[test]
fn columns_as_pixels() {
    const W: usize = 13;
    const H: usize = 11;
    let mut r = Rng(11);
    for _ in 0..3000 {
        let init: Vec<u8> = (0..Frame::<2, W, H>::LEN).map(|_| r.next(256) as u8).collect();
        let x = r.next(W as u32 + 2) as i32 - 1;
        let (a, b) = (r.next(H as u32 + 4) as i32 - 2, r.next(H as u32 + 4) as i32 - 2);
        let level = r.next(4) as u8;
        let ink = if r.next(2) == 0 { AA } else { SOLID };
        let mut want = init.clone();
        let mut f = Frame::<2, W, H>::new(&mut want);
        for y in a..=b {
            f.put_level(x, y, if level == 0 { 3 } else { level }, &ink);
        }
        let mut got = init.clone();
        let mut f = Frame::<2, W, H>::new(&mut got);
        if level == 0 {
            f.vfill(x, a, b, &ink);
        } else {
            f.vraise(x, a, b, level, &ink);
        }
        assert_eq!(got, want, "x {x} a {a} b {b} level {level} {ink:?}");
    }
}

const W: usize = 101;
const H: usize = 67;

/// A scene of every shape and a text, in the text ink and a solid one, on
/// the background index 3: the indices of each pixel.
fn scene<const BPP: u32, const S: usize>(ink: &Ink) -> Vec<u8> {
    let stride = row_bytes::<BPP>(W);
    // the background, index 3, at each depth
    let bg = match BPP {
        2 => 0x00,
        4 => 0x33,
        _ => 3,
    };
    let mut buf = vec![bg; stride * H];
    let corner = Corner::<16>::new(9, 40, 26);
    let inner = Corner::<16>::new(6, 34, 20);
    let mut y0 = 0;
    while y0 < H {
        let h = S.min(H - y0);
        let mut strip = vec![bg; stride * S];
        strip[..stride * h].copy_from_slice(&buf[y0 * stride..(y0 + h) * stride]);
        {
            let mut f = Frame::<BPP, W, S>::strip(&mut strip, y0 as i32);
            Line::new(3, 5, 190, 120, 2).draw(&mut f, ink);
            Line::new(200, 7, 11, 131, 1).draw(&mut f, ink);
            Line::new(31, 2, 37, 133, 3).draw(&mut f, ink);
            RoundBox::new(50, 30, 40, 26, corner.table()).rows(&mut f, ink);
            RoundBox::new(5, 36, 40, 26, corner.table()).frame(3, inner.table()).rows(&mut f, ink);
            Arc::ring(141, 61, 25, 3).draw(&mut f, ink);
            Arc::new(61, 101, 30, 2, 10, -3, -4, 9).draw(&mut f, ink);
            Slab::new(10, 120, 180, 60, 4, Cut::X(10, 180)).draw(&mut f, ink);
            text(&mut f, FONT, -3, 20, "Over 2 bpp", ink);
            text(&mut f, FONT, 60, 64, "Wg", ink);
        }
        buf[y0 * stride..(y0 + h) * stride].copy_from_slice(&strip[..stride * h]);
        y0 += S;
    }
    let mut out = Vec::new();
    for y in 0..H {
        for x in 0..W {
            out.push(get::<BPP>(&buf[y * stride..(y + 1) * stride], x));
        }
    }
    out
}

/// The same indices at 2, 4 and 8 bpp, the whole frame and strips of 1, 5
/// and 8 rows; something drawn at each level.
#[test]
fn same_at_every_depth() {
    for ink in [AA, SOLID] {
        let want = scene::<8, H>(&ink);
        for l in 0..3u8 {
            assert!(want.contains(&l) || (!ink.is_aa() && l > 0), "{ink:?}: no pixel of index {l}");
        }
        assert_eq!(scene::<4, H>(&ink), want, "4 bpp {ink:?}");
        assert_eq!(scene::<2, H>(&ink), want, "2 bpp {ink:?}");
        assert_eq!(scene::<2, 1>(&ink), want, "2 bpp, strips of 1, {ink:?}");
        assert_eq!(scene::<2, 5>(&ink), want, "2 bpp, strips of 5, {ink:?}");
        assert_eq!(scene::<2, 8>(&ink), want, "2 bpp, strips of 8, {ink:?}");
    }
}

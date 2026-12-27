//! Text against a direct reference: each glyph's every pixel, in the order
//! of the glyphs, through `Ink::index`, unclipped, then cut to the frame.
//! Texts across the frame's edges, at odd and even columns, overlapping in
//! one ink and in two, an anti-aliased ink and a solid one; at 4 and 8 bpp;
//! the whole frame and strips of 1, 5 and 16 rows.
use minimal_draw::font::Font;
use minimal_draw::ink::{Frame, Ink, get, row_bytes};
use minimal_draw::text::text;

include!("../../primitives/bench/sunton/src/menu_font.rs");
const FONT: Font = Font(&TEXT);

/// An odd width: at 4 bpp the last byte's low half is padding.
const W: usize = 97;
const H: usize = 61;

const A: Ink = Ink::aa(1);
const B: Ink = Ink::aa(5);
const S: Ink = Ink::solid(9);

/// A text drawn: the pen, the string, the ink.
type Draw = (i32, i32, &'static str, Ink);

struct Rng(u32);
impl Rng {
    fn next(&mut self, n: i32) -> i32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.0 >> 8) % n as u32) as i32
    }
}

/// The indices, W × H, by the direct reference.
fn direct(draws: &[Draw]) -> Vec<u8> {
    let mut px = vec![0u8; W * H];
    for &(x, y, s, ink) in draws {
        let mut pen = x;
        for c in s.chars() {
            let Some(g) = FONT.glyph(c as u32) else { continue };
            let (left, top) = (pen + g.x as i32, y - g.y as i32);
            for i in 0..g.h as i32 {
                for j in 0..g.w as i32 {
                    let (cx, cy) = (left + j, top + i);
                    if cx < 0 || cy < 0 || cx >= W as i32 || cy >= H as i32 {
                        continue;
                    }
                    let p = &mut px[cy as usize * W + cx as usize];
                    if let Some(n) = ink.index(g.level((i * g.w as i32 + j) as usize), *p) {
                        *p = n;
                    }
                }
            }
            pen += g.advance as i32;
        }
    }
    px
}

/// The indices of a frame at `BPP`.
fn indices<const BPP: u32>(buf: &[u8]) -> Vec<u8> {
    let s = row_bytes::<BPP>(W);
    (0..W * H).map(|p| get::<BPP>(&buf[(p / W) * s..], p % W)).collect()
}

fn whole<const BPP: u32>(draws: &[Draw]) -> Vec<u8> {
    let mut buf = vec![0u8; Frame::<BPP, W, H>::LEN];
    let mut f = Frame::<BPP, W, H>::new(&mut buf);
    for &(x, y, s, ink) in draws {
        text(&mut f, FONT, x, y, s, &ink);
    }
    buf
}

/// The strips cover the frame's rows and the rest of the last strip.
fn strips<const BPP: u32, const R: usize>(draws: &[Draw]) -> Vec<u8> {
    let mut buf = vec![0u8; H.div_ceil(R) * Frame::<BPP, W, R>::LEN];
    for (k, b) in buf.chunks_mut(Frame::<BPP, W, R>::LEN).enumerate() {
        let mut f = Frame::<BPP, W, R>::strip(b, (k * R) as i32);
        for &(x, y, s, ink) in draws {
            text(&mut f, FONT, x, y, s, &ink);
        }
    }
    buf.truncate(Frame::<BPP, W, H>::LEN);
    buf
}

fn check<const BPP: u32>(draws: &[Draw], what: &str) {
    let want = direct(draws);
    let frame = whole::<BPP>(draws);
    let got = indices::<BPP>(&frame);
    let diff: Vec<_> = (0..W * H).filter(|&p| got[p] != want[p]).map(|p| (p % W, p / W, got[p], want[p])).take(8).collect();
    assert!(diff.is_empty(), "bpp {BPP}, {what}: (x, y, drawn, direct) {diff:?}");
    for (r, s) in [(1, strips::<BPP, 1>(draws)), (5, strips::<BPP, 5>(draws)), (16, strips::<BPP, 16>(draws))] {
        assert!(s == frame, "bpp {BPP}, {what}: strips of {r} rows differ from the whole frame");
    }
}

fn both(draws: &[Draw], what: &str) {
    check::<8>(draws, what);
    check::<4>(draws, what);
}

const TEXTS: [&str; 6] = ["Hello, world", "Settings 0123456789", "gjpqy|WMm@", "Ag", "%&#?!", "Tl"];

#[test]
fn single() {
    for ink in [A, S] {
        for x in -30..4 {
            both(&[(x, 20, "Wg Settings", ink)], &format!("x {x}"));
        }
        for y in -10..H as i32 + 10 {
            both(&[(70, y, "MW%", ink)], &format!("y {y}"));
        }
    }
}

#[test]
fn overlapping() {
    // one ink: the higher level; two inks: the last write
    both(&[(3, 24, "Hello", A), (4, 25, "Hello", A)], "one ink");
    both(&[(3, 24, "Hello", A), (4, 25, "Hello", B)], "two inks");
    both(&[(3, 24, "Hello", A), (4, 25, "Hello", S), (5, 26, "Hello", A)], "solid between");
}

#[test]
fn random() {
    let mut rng = Rng(7);
    let inks = [A, B, S];
    for n in 0..1500 {
        let k = 1 + rng.next(4) as usize;
        let draws: Vec<Draw> = (0..k)
            .map(|_| (rng.next(W as i32 + 60) - 50, rng.next(H as i32 + 40) - 10, TEXTS[rng.next(6) as usize], inks[rng.next(3) as usize]))
            .collect();
        both(&draws, &format!("case {n}: {draws:?}"));
    }
}

#[test]
fn advance() {
    let mut buf = vec![0u8; Frame::<8, W, H>::LEN];
    let mut f = Frame::<8, W, H>::new(&mut buf);
    let s = "Hello, world";
    let want: i32 = s.chars().map(|c| FONT.glyph(c as u32).unwrap().advance as i32).sum();
    assert_eq!(text(&mut f, FONT, 5, 20, s, &A), want);
}

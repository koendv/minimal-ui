// The cases of the bench of the slab (step 3 of the port,
// CLUT-ENGINE-PLAN.md), for the Nucleo (ffi/src/lib.rs, rs_slab_step) and
// the Sunton (bench/sunton, key k): included by both. A frame of 240 x 240.
//
// Cases, `SLAB_CASES` of them:
//  0 to 11  a thick line as a slab (`Slab::line`), 100 pixels from the
//           centre at 0, 30, 45, 70 degrees by 3, widths 2, 8, 16; by `draw`
//  12       the line at 70 degrees, width 8, in strips of 16 rows, by `draw`
//  13       the fan of 24 lines as slabs, widths 1 to 12
//  14       the four traces, 240 samples a column apart, width 2: a slab a
//           segment, cut at the samples' columns, by `draw`
//  15       the same by `rows`
//  16       the same, a thick line a segment (`Line::draw`)
//  17       14 in strips of 16 rows
//  18       16 in strips of 16 rows
//  19 + c, c < 12: case c by `rows`; 31 + c by `cols` (minimal-draw only):
//           the crossover of `draw`'s rule
// The primitives' (a byte `pair << 4 | level`, rows only): 0 to 11 and 13,
// 12 whole, 14 and 15 the trace's slabs, 16 the trace's lines; 17, 18
// nothing. In strips a segment is made only for the strips its rows reach.

use minimal_draw::ink::{Frame, Ink};
use minimal_draw::line::Line;
use minimal_draw::slab::{Cut, Slab};

pub const SLAB_CASES: usize = 19;

/// The ends of case `c`, doubled; its width.
fn case(c: usize) -> (i32, i32, i32, i32, i32) {
    const ENDS: [(i32, i32); 4] = [(441, 241), (414, 141), (382, 100), (309, 53)];
    let (ex, ey) = ENDS[c / 3];
    (241, 241, ex, ey, [2, 8, 16][c % 3])
}

/// Line `k` of the fan: every 15°, from radius 24 to 112, widths 1, 2, 3,
/// 5, 8, 12; doubled.
fn fan(k: i32) -> (i32, i32, i32, i32, i32) {
    let (s, c) = (primitives::math::sin(60 * k), primitives::math::cos(60 * k));
    let at = |r: i32| (240 + (2 * r * c + 16384) / 32768, 240 - (2 * r * s + 16384) / 32768);
    let ((ax, ay), (bx, by)) = (at(24), at(112));
    (ax, ay, bx, by, [1, 2, 3, 5, 8, 12][k as usize % 6])
}

const INK: Ink = Ink::aa(3);
/// The traces' inks, one a trace.
const TRACE_INKS: [Ink; 4] = [Ink::aa(3), Ink::aa(6), Ink::aa(9), Ink::aa(12)];

#[inline(never)]
pub fn old(c: usize, ys: &[[i32; 240]; 4], fb: &mut [u8]) {
    use primitives::slab::Slab;
    match c {
        13 => {
            for k in 0..24 {
                let (ax, ay, bx, by, w) = fan(k);
                Slab::line(ax, ay, bx, by, w, 3).rows(fb, 240, 240);
            }
        }
        14 | 15 => primitives::trace::frame(ys, 240, 0, 2, 1, fb, 240, 240),
        16 => primitives::trace::frame(ys, 240, 0, 2, 0, fb, 240, 240),
        17.. => {}
        _ => {
            let (ax, ay, bx, by, w) = case(if c == 12 { 10 } else { c });
            Slab::line(ax, ay, bx, by, w, 3).rows(fb, 240, 240);
        }
    }
}

#[inline(never)]
pub fn new<const BPP: u32>(c: usize, ys: &[[i32; 240]; 4], fb: &mut [u8]) {
    match c {
        12 => line_strips::<BPP>(fb),
        13 => {
            let f = &mut Frame::<BPP, 240, 240>::new(fb);
            for k in 0..24 {
                let (ax, ay, bx, by, w) = fan(k);
                Slab::line(ax, ay, bx, by, w).draw(f, &INK);
            }
        }
        14..=16 => trace::<BPP, 240>(c - 14, ys, &mut Frame::<BPP, 240, 240>::new(fb)),
        17 | 18 => {
            for (k, s) in fb.chunks_mut(Frame::<BPP, 240, 16>::LEN).take(15).enumerate() {
                let f = &mut Frame::<BPP, 240, 16>::strip(s, 16 * k as i32);
                trace::<BPP, 16>(if c == 17 { 0 } else { 2 }, ys, f);
            }
        }
        19..=42 => {
            let (ax, ay, bx, by, w) = case((c - 19) % 12);
            let (s, f) = (Slab::line(ax, ay, bx, by, w), &mut Frame::<BPP, 240, 240>::new(fb));
            if c < 31 { s.rows(f, &INK) } else { s.cols(f, &INK) }
        }
        _ => {
            let (ax, ay, bx, by, w) = case(c);
            Slab::line(ax, ay, bx, by, w).draw(&mut Frame::<BPP, 240, 240>::new(fb), &INK);
        }
    }
}

#[inline(never)]
fn line_strips<const BPP: u32>(fb: &mut [u8]) {
    let (ax, ay, bx, by, w) = case(10);
    let s = Slab::line(ax, ay, bx, by, w);
    for (k, b) in fb.chunks_mut(Frame::<BPP, 240, 16>::LEN).take(15).enumerate() {
        s.draw(&mut Frame::<BPP, 240, 16>::strip(b, 16 * k as i32), &INK);
    }
}

/// The four traces into `f`, width `TW`: `how` 0 a slab a segment by
/// `draw`, 1 by `rows`, 2 a thick line a segment. A segment not made for a
/// frame its rows miss: a line's the samples' rows and the width; a
/// slab's, cut at the samples' columns, a parallelogram with vertical
/// sides `w·√(1 + m²)` long, the samples' rows and half the rise for the
/// half column beyond each, `w/2 · (1 + |rise|)` more; 2 pixels more for
/// the levels. Doubled.
#[inline(never)]
fn trace<const BPP: u32, const H: usize>(how: usize, ys: &[[i32; 240]; 4], f: &mut Frame<'_, BPP, 240, H>) {
    const TW: i32 = 2;
    let (r0, r1) = (f.y0(), f.y0() + H as i32 - 1);
    for (ys, ink) in ys.iter().zip(&TRACE_INKS) {
        for (i, s) in ys.windows(2).enumerate() {
            let rise = (s[1] - s[0]).abs();
            let m = if how == 2 { 2 * TW + 4 } else { rise / 2 + TW * (2 + rise) / 2 + 4 };
            let (top, bottom) = ((s[0].min(s[1]) - m).div_euclid(2), (s[0].max(s[1]) + m).div_euclid(2));
            if bottom < r0 || top > r1 {
                continue;
            }
            let (xa, xb) = (i as i32, i as i32 + 1);
            match how {
                0 => Slab::new(2 * xa + 1, s[0], 2 * xb + 1, s[1], TW, Cut::X(xa, xb)).draw(f, ink),
                1 => Slab::new(2 * xa + 1, s[0], 2 * xb + 1, s[1], TW, Cut::X(xa, xb)).rows(f, ink),
                _ => Line::new(2 * xa + 1, s[0], 2 * xb + 1, s[1], TW).draw(f, ink),
            }
        }
    }
}

// The cases of the bench of the arc (step 4 of the port,
// CLUT-ENGINE-PLAN.md), for the Nucleo (ffi/src/lib.rs, rs_arc_step) and
// the Sunton (bench/sunton, key g): included by both. A frame of 240 x 240,
// the centre on pixel (120, 120).
//
// Cases, `ARC_CASES` of them, the sizes of the ring's table ("The ring"):
//  0 to 3   the full ring: r 10 w 2, r 40 w 5, r 100 w 12, a disc (r 30 w
//           60: radius 60)
//  4 to 7   the same as the dial's arc: 270° clockwise from 135°, the
//           start (-1, 1), the end (1, 1)
// The primitives' (a byte `pair << 4 | level`): 0 to 3 `WuRing`; 4 to 7
// the dial: its ring (`WuRing::with_outer`, the outer radius r + w/2
// rounded down) and its whole arc painted, the pairs rewritten in its
// boxes of 15°, at the sweep of 270°.

use minimal_draw::arc::Arc;
use minimal_draw::ink::{Frame, Ink};

pub const ARC_CASES: usize = 8;

/// The centre, doubled, and the ring of case `c`: r, w.
const C2: i32 = 241;
const RINGS: [(i32, i32); 4] = [(10, 2), (40, 5), (100, 12), (30, 60)];

const INK: Ink = Ink::aa(3);

#[inline(never)]
pub fn old(c: usize, fb: &mut [u8]) {
    use primitives::dial::{Dial, RANGE};
    use primitives::wu_ring::WuRing;
    let (r, w) = RINGS[c % 4];
    if c < 4 {
        WuRing::new(C2, C2, r, w, 3).draw(fb, 240, 240, true, true);
    } else {
        let mut d = Dial::new(C2, C2, (2 * r + w) / 2, w, 240, 240);
        d.draw_ring(fb);
        d.set_sweep(RANGE);
        d.boxes(0, RANGE, |b| d.paint(fb, b));
    }
}

#[inline(never)]
pub fn new<const BPP: u32>(c: usize, fb: &mut [u8]) {
    let (r, w) = RINGS[c % 4];
    let a = if c < 4 { Arc::ring(C2, C2, r, w) } else { Arc::new(C2, C2, r, w, -1, 1, 1, 1) };
    a.draw(&mut Frame::<BPP, 240, 240>::new(fb), &INK);
}

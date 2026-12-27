// The cases of the bench of the arc replaced (CLUT-ENGINE-PLAN.md, "The
// arc replaced, agreed"): minimal-draw's arc before (../arc_old.rs,
// included before this file) and after, for the Nucleo (ffi/src/lib.rs,
// rs_arcw_step) and the Sunton (key q). A frame of 240 x 240, the centre
// on the pixel corner (120, 120), as the Sunton's dial.
//
// Cases, `ARCW_CASES` of them:
//  0 to 3   the full ring: r 10 w 2, r 40 w 6, r 100 w 12, a disc of
//           radius 60 (r 30 w 60), as ../new_arc_cases.rs
//  4 to 7   the dial's arc of the same rings: 270° clockwise from 135°
//  8        the watch's track: the ring r 112 w 16, outer radius 120
//  9 to 14  the watch's gauge on that track, from 135° clockwise to 180°,
//           225°, 270°, 315°, 0° and 45°: sweeps of 45° to 270°; the
//           sweep of 180° a half turn, the samples on its lines among them
//
// The old and the new arc each called the same way, every argument
// through black_box: no constant folded into either, their sizes compared
// as an application's.

// Frame and Ink: imported by ../arc_old.rs, in the same module.

pub const ARCW_CASES: usize = 15;

/// The centre, doubled.
const C2: i32 = 240;
const RINGS: [(i32, i32); 4] = [(10, 2), (40, 6), (100, 12), (30, 60)];
const ENDS: [(i32, i32); 6] = [(-1, 0), (-1, -1), (0, -1), (1, -1), (1, 0), (1, 1)];

const INK: Ink = Ink::aa(3);

/// Case `c`: r, w, the end, and whether a full ring.
fn case(c: usize) -> (i32, i32, (i32, i32), bool) {
    if c < 8 {
        let (r, w) = RINGS[c % 4];
        (r, w, (1, 1), c < 4)
    } else {
        (112, 16, if c == 8 { (1, 1) } else { ENDS[c - 9] }, c == 8)
    }
}

/// The old arc, case `c`.
#[inline(never)]
pub fn old<const BPP: u32>(c: usize, fb: &mut [u8]) {
    use core::hint::black_box as o;
    let (r, w, e, ring) = case(c);
    let a = if o(ring) {
        Arc::ring(o(C2), o(C2), o(r), o(w))
    } else {
        Arc::new(o(C2), o(C2), o(r), o(w), o(-1), o(1), o(e.0), o(e.1))
    };
    a.draw(&mut Frame::<BPP, 240, 240>::new(fb), &INK);
}

/// The new arc, case `c`.
#[inline(never)]
pub fn new<const BPP: u32>(c: usize, fb: &mut [u8]) {
    use core::hint::black_box as o;
    let (r, w, e, ring) = case(c);
    let a = if o(ring) {
        minimal_draw::arc::Arc::ring(o(C2), o(C2), o(r), o(w))
    } else {
        minimal_draw::arc::Arc::new(o(C2), o(C2), o(r), o(w), o(-1), o(1), o(e.0), o(e.1))
    };
    a.draw(&mut Frame::<BPP, 240, 240>::new(fb), &INK);
}

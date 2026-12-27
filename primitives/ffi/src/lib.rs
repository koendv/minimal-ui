//! The primitives for the C benches (../bench/nucleo): the ring by rows
//! and its parts, the Wu ring, the thick line by rows and by Murphy's
//! walk, against Celis's, and the quadratic Bézier and its split.
#![no_std]

use core::mem::{MaybeUninit, size_of};
use primitives::{bezier, celis, ring::Ring, wu_ring::WuRing};

/// The size of the storage `rs_ring_init` needs.
#[unsafe(no_mangle)]
pub extern "C" fn rs_ring_size() -> usize {
    size_of::<Ring>()
}

/// # Safety
/// `g` points to `rs_ring_size()` bytes, aligned to 4.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_ring_init(g: *mut MaybeUninit<Ring>, cx2: i32, cy2: i32, r: i32, w: i32, pair: u8) {
    unsafe { (*g).write(Ring::new(cx2, cy2, r, w, pair)) };
}

/// # Safety
/// `g` initialised by `rs_ring_init`; `row` points to `width` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_ring_row(g: *mut Ring, y: i32, row: *mut u8, width: i32) {
    let row = unsafe { core::slice::from_raw_parts_mut(row, width as usize) };
    unsafe { (*g).row(y, row) };
}

/// The walks of row `y` alone, nothing drawn: the bench's split of a row.
///
/// # Safety
/// `g` initialised by `rs_ring_init`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_ring_walks(g: *mut Ring, y: i32, _row: *mut u8, _width: i32) {
    unsafe { (*g).walks(y) };
}

/// Row `y`, the bands alone: the bench's split of the drawing.
///
/// # Safety
/// As `rs_ring_row`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_ring_row_bands(g: *mut Ring, y: i32, row: *mut u8, width: i32) {
    let row = unsafe { core::slice::from_raw_parts_mut(row, width as usize) };
    unsafe { (*g).row_bands(y, row) };
}

/// Row `y`, the fills alone: the bench's split of the drawing.
///
/// # Safety
/// As `rs_ring_row`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_ring_row_fills(g: *mut Ring, y: i32, row: *mut u8, width: i32) {
    let row = unsafe { core::slice::from_raw_parts_mut(row, width as usize) };
    unsafe { (*g).row_fills(y, row) };
}

/// Nothing: the cost of the call, for the bench.
#[unsafe(no_mangle)]
#[inline(never)]
pub extern "C" fn rs_ring_nop(_g: *mut Ring, _y: i32, _row: *mut u8, _width: i32) {
    core::hint::black_box(());
}

/// The intensity at pixel (x, y) by the per-pixel formula: the bench's
/// ceiling.
///
/// # Safety
/// `g` initialised by `rs_ring_init`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_ring_direct(g: *const Ring, x: i32, y: i32) -> i32 {
    unsafe { (*g).direct(x, y) }
}

/// A whole ring into a frame buffer (`width` × `height`, rows of `width`
/// bytes) by `Ring`, row by row.
///
/// # Safety
/// `buf` points to `width * height` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_ring_frame(cx2: i32, cy2: i32, r: i32, w: i32, buf: *mut u8, width: i32, height: i32) {
    let buf = unsafe { core::slice::from_raw_parts_mut(buf, (width * height) as usize) };
    let mut g = Ring::new(cx2, cy2, r, w, 3);
    for (y, row) in buf.chunks_exact_mut(width as usize).enumerate() {
        g.row(y as i32, row);
    }
}

/// A whole ring into a frame buffer by the two Wu circles; `halves`: each
/// half computed apart, else each row computed once and written twice.
///
/// # Safety
/// `buf` points to `width * height` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_wu_frame(cx2: i32, cy2: i32, r: i32, w: i32, buf: *mut u8, width: i32, height: i32, halves: i32) {
    let buf = unsafe { core::slice::from_raw_parts_mut(buf, (width * height) as usize) };
    let g = WuRing::new(cx2, cy2, r, w, 3);
    if halves != 0 {
        g.draw(buf, width as usize, height, true, false);
        g.draw(buf, width as usize, height, false, true);
    } else {
        g.draw(buf, width as usize, height, true, true);
    }
}

/// A thick line into a frame buffer: `how` 0 by rows, 1 by Murphy's walk,
/// 2 by columns, 3 by the fewer scan lines (`draw`), 4 as a slab (the
/// ends cut straight).
///
/// # Safety
/// `buf` points to `width * height` bytes.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn rs_line_frame(ax2: i32, ay2: i32, bx2: i32, by2: i32, w: i32, buf: *mut u8, width: i32, height: i32, how: i32) {
    let buf = unsafe { core::slice::from_raw_parts_mut(buf, (width * height) as usize) };
    let l = primitives::line::Line::new(ax2, ay2, bx2, by2, w, 3);
    match how {
        1 => l.murphy(buf, width as usize, height),
        2 => l.cols(buf, width as usize, height),
        3 => l.draw(buf, width as usize, height),
        4 => primitives::slab::Slab::line(ax2, ay2, bx2, by2, w, 3).rows(buf, width as usize, height),
        _ => l.rows(buf, width as usize, height),
    }
}

/// The thick line three ways: `kind` 0 the rows, the ends at the pixel
/// centres (doubled `2x + 1`); 1 Celis's by steps; 2 Celis's by the true
/// width.
///
/// # Safety
/// `buf` points to `width * height` bytes.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn rs_cmp_frame(kind: i32, ax: i32, ay: i32, bx: i32, by: i32, w: i32, buf: *mut u8, width: i32, height: i32) {
    let buf = unsafe { core::slice::from_raw_parts_mut(buf, (width * height) as usize) };
    match kind {
        0 => primitives::line::Line::new(2 * ax + 1, 2 * ay + 1, 2 * bx + 1, 2 * by + 1, w, 3).rows(buf, width as usize, height),
        k => {
            let m = if k == 1 { celis::Width::Steps } else { celis::Width::True };
            celis::draw((ax as isize, ay as isize), (bx as isize, by as isize), w as isize, m, buf, width as usize, height as isize, 3)
        }
    }
}

/// The quadratic Bézier: `kind` 0 i128, 1 i64, 2 i32; `aa` 0 aliased,
/// else anti-aliased.
///
/// # Safety
/// `buf` points to `width * height` bytes.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn rs_bez_frame(kind: i32, x0: i32, y0: i32, x1: i32, y1: i32, x2: i32, y2: i32, aa: i32, buf: *mut u8, width: i32, height: i32) {
    let buf = unsafe { core::slice::from_raw_parts_mut(buf, (width * height) as usize) };
    let p = |x: i32, y: i32| (x as isize, y as isize);
    bezier::draw(kind as u32, p(x0, y0), p(x1, y1), p(x2, y2), aa != 0, buf, width as usize, height as usize, 1);
}

/// The split of the i32 version (`bezier::split`).
///
/// # Safety
/// `buf` points to `width * height` bytes.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn rs_bez_split(stage: i32, x0: i32, y0: i32, x1: i32, y1: i32, x2: i32, y2: i32, aa: i32, buf: *mut u8, width: i32, height: i32) -> i64 {
    let buf = unsafe { core::slice::from_raw_parts_mut(buf, (width * height) as usize) };
    let p = |x: i32, y: i32| (x as isize, y as isize);
    bezier::split(stage as u32, p(x0, y0), p(x1, y1), p(x2, y2), aa != 0, buf, width as usize, height as usize)
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

/// The rounded box, case `c`: 0 a button 224 × 32, radius 8, the corner a
/// const; 1 the same, the corner made at run time; 2 a pill 224 × 32,
/// radius 16, const; 3 a panel 200 × 120, radius 16, const; 4 the same, at
/// run time; 5 a plain box 224 × 32, radius 0; 6 the corner alone, radius
/// 16, at run time; 7 the corner alone, radius 255; 8 the button a frame 2
/// thick; 9 a frame 1 thick; 10 a focus move: two buttons, one above the
/// other, their boxes cleared, the one a frame 2 thick, the other filled.
///
/// # Safety
/// `buf` points to `width * height` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_rbox_frame(c: i32, buf: *mut u8, width: i32, height: i32) {
    use primitives::rbox::{Corner, RoundBox};
    static BUTTON: Corner<8> = Corner::new(8, 224, 32);
    static PILL: Corner<16> = Corner::new(16, 224, 32);
    static PANEL: Corner<16> = Corner::new(16, 200, 120);
    static INNER2: Corner<8> = Corner::new(6, 220, 28);
    static INNER1: Corner<8> = Corner::new(7, 222, 30);
    let buf = unsafe { core::slice::from_raw_parts_mut(buf, (width * height) as usize) };
    let (s, h) = (width as usize, height);
    match c {
        0 => RoundBox::new(8, 104, 224, 32, BUTTON.table(), 3).rows(buf, s, h),
        1 => old_button(buf, s, h),
        2 => RoundBox::new(8, 104, 224, 32, PILL.table(), 3).rows(buf, s, h),
        3 => RoundBox::new(20, 60, 200, 120, PANEL.table(), 3).rows(buf, s, h),
        4 => old_panel(buf, s, h),
        5 => RoundBox::new(8, 104, 224, 32, &[], 3).rows(buf, s, h),
        6 => corner16(),
        8 => RoundBox::new(8, 104, 224, 32, BUTTON.table(), 3).frame(2, INNER2.table()).rows(buf, s, h),
        9 => RoundBox::new(8, 104, 224, 32, BUTTON.table(), 3).frame(1, INNER1.table()).rows(buf, s, h),
        10 => {
            for y in 64..136 {
                buf[y * s + 8..y * s + 232].fill(0);
            }
            RoundBox::new(8, 64, 224, 32, BUTTON.table(), 3).frame(2, INNER2.table()).rows(buf, s, h);
            RoundBox::new(8, 104, 224, 32, BUTTON.table(), 3).rows(buf, s, h);
        }
        _ => corner255(),
    }
}

/// The cases with a table at run time, each its own function: the stack of
/// the dispatch not theirs.
#[inline(never)]
fn old_button(buf: &mut [u8], s: usize, h: i32) {
    use primitives::rbox::{Corner, RoundBox};
    let k = Corner::<8>::new(core::hint::black_box(8), 224, 32);
    RoundBox::new(8, 104, 224, 32, k.table(), 3).rows(buf, s, h)
}

#[inline(never)]
fn old_panel(buf: &mut [u8], s: usize, h: i32) {
    use primitives::rbox::{Corner, RoundBox};
    let k = Corner::<16>::new(core::hint::black_box(16), 200, 120);
    RoundBox::new(20, 60, 200, 120, k.table(), 3).rows(buf, s, h)
}

#[inline(never)]
fn corner16() {
    core::hint::black_box(minimal_draw::rbox::Corner::<16>::new(core::hint::black_box(16), 200, 120));
}

#[inline(never)]
fn corner255() {
    core::hint::black_box(minimal_draw::rbox::Corner::<255>::new(core::hint::black_box(255), 510, 510));
}

static mut TRACES: [[[i32; 240]; 4]; 2] = [[[0; 240]; 4]; 2];

/// The four test signals, 240 samples a column apart and 60 four apart.
#[unsafe(no_mangle)]
pub extern "C" fn rs_trace_setup() {
    // in place: two sets of 3840 bytes on the stack overflow it
    let t = unsafe { &mut *core::ptr::addr_of_mut!(TRACES) };
    for (set, (n, sh)) in t.iter_mut().zip([(240, 0), (60, 2)]) {
        for (k, c) in set.iter_mut().enumerate() {
            for (i, y) in c.iter_mut().take(n).enumerate() {
                *y = primitives::trace::signal(k, (i as i32) << sh);
            }
        }
    }
}

/// The four traces into a frame buffer, `sh` 0 (240 samples) or 2 (60),
/// `how` 0 thick lines, 1 slabs, 2 columns, 3 and 4 the lines' split, 5
/// the polyline.
///
/// # Safety
/// `buf` points to `width * height` bytes; `rs_trace_setup` called.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_trace_frame(how: i32, sh: i32, w: i32, buf: *mut u8, width: i32, height: i32) {
    let buf = unsafe { core::slice::from_raw_parts_mut(buf, (width * height) as usize) };
    let t = unsafe { &*core::ptr::addr_of!(TRACES) };
    let (ys, n) = if sh == 0 { (&t[0], 240) } else { (&t[1], 60) };
    primitives::trace::frame(ys, n, sh as u32, w, how as u8, buf, width as usize, height);
}

/// The bench of minimal-draw's writes (step 0 of the port): the cases of
/// ../bench/ink_cases.rs.
mod ink {
    include!("../../bench/ink_cases.rs");
}

/// # Safety
/// `buf` points to 240 × 240 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_ink_prep(c: i32, buf: *mut u8) {
    let buf = unsafe { core::slice::from_raw_parts_mut(buf, ink::INK_FRAME) };
    ink::ink_prep(c as usize, buf);
}

/// # Safety
/// As `rs_ink_prep`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_ink_run(c: i32, buf: *mut u8) {
    let buf = unsafe { core::slice::from_raw_parts_mut(buf, ink::INK_FRAME) };
    ink::INK_FNS[c as usize](buf);
}

/// The number of cases.
#[unsafe(no_mangle)]
pub extern "C" fn rs_ink_cases() -> i32 {
    ink::INK_CASES as i32
}

/// The pixels of case `c`.
#[unsafe(no_mangle)]
pub extern "C" fn rs_ink_pixels(c: i32) -> u32 {
    ink::ink_pixels(c as usize)
}

/// The bytes of a frame and of an ink.
#[unsafe(no_mangle)]
pub extern "C" fn rs_ink_ram(which: i32) -> u32 {
    let (f, i) = ink::ink_ram();
    if which == 0 { f as u32 } else { i as u32 }
}

/// The rounded box of minimal-draw, the cases of `rs_rbox_frame` with the
/// same coordinates, into a frame of 240 × 240 at `bpp`, 8 or 4, in an
/// anti-aliased ink.
///
/// # Safety
/// `buf` points to 240 × 240 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_rbox_draw(c: i32, bpp: i32, buf: *mut u8) {
    let buf = unsafe { core::slice::from_raw_parts_mut(buf, 240 * 240) };
    if bpp == 8 {
        rbox_draw(c, &mut minimal_draw::ink::Frame::<8, 240, 240>::new(buf));
    } else {
        rbox_draw(c, &mut minimal_draw::ink::Frame::<4, 240, 240>::new(buf));
    }
}

#[inline(never)]
fn rbox_draw<const BPP: u32>(c: i32, f: &mut minimal_draw::ink::Frame<'_, BPP, 240, 240>) {
    use minimal_draw::ink::Ink;
    use minimal_draw::rbox::{Corner, RoundBox};
    static BUTTON: Corner<8> = Corner::new(8, 224, 32);
    static PILL: Corner<16> = Corner::new(16, 224, 32);
    static PANEL: Corner<16> = Corner::new(16, 200, 120);
    static INNER2: Corner<8> = Corner::new(6, 220, 28);
    static INNER1: Corner<8> = Corner::new(7, 222, 30);
    const INK: Ink = Ink::aa(3);
    const BG: Ink = Ink::solid(0);
    match c {
        0 => RoundBox::new(8, 104, 224, 32, BUTTON.table()).rows(f, &INK),
        1 => new_button(f, &INK),
        2 => RoundBox::new(8, 104, 224, 32, PILL.table()).rows(f, &INK),
        3 => RoundBox::new(20, 60, 200, 120, PANEL.table()).rows(f, &INK),
        4 => new_panel(f, &INK),
        5 => RoundBox::new(8, 104, 224, 32, &[]).rows(f, &INK),
        6 => corner16(),
        8 => RoundBox::new(8, 104, 224, 32, BUTTON.table()).frame(2, INNER2.table()).rows(f, &INK),
        9 => RoundBox::new(8, 104, 224, 32, BUTTON.table()).frame(1, INNER1.table()).rows(f, &INK),
        10 => {
            for y in 64..136 {
                f.fill(y, 8, 231, &BG);
            }
            RoundBox::new(8, 64, 224, 32, BUTTON.table()).frame(2, INNER2.table()).rows(f, &INK);
            RoundBox::new(8, 104, 224, 32, BUTTON.table()).rows(f, &INK);
        }
        _ => corner255(),
    }
}

#[inline(never)]
fn new_button<const BPP: u32>(f: &mut minimal_draw::ink::Frame<'_, BPP, 240, 240>, ink: &minimal_draw::ink::Ink) {
    use minimal_draw::rbox::{Corner, RoundBox};
    let k = Corner::<8>::new(core::hint::black_box(8), 224, 32);
    RoundBox::new(8, 104, 224, 32, k.table()).rows(f, ink)
}

#[inline(never)]
fn new_panel<const BPP: u32>(f: &mut minimal_draw::ink::Frame<'_, BPP, 240, 240>, ink: &minimal_draw::ink::Ink) {
    use minimal_draw::rbox::{Corner, RoundBox};
    let k = Corner::<16>::new(core::hint::black_box(16), 200, 120);
    RoundBox::new(20, 60, 200, 120, k.table()).rows(f, ink)
}

/// The thick line, step 2 of the port (bench/nucleo/line2_bench.c): case
/// `c` 0 to 11 a line of 100 pixels from the centre, the angle 0, 30, 45,
/// 70 by 3, the width 2, 8, 16; 12 the line at 70°, width 8, in strips of
/// 16 rows (the primitives': whole); 13 a fan of 24 lines, widths 1 to
/// 12; 14 the line of 12 by rows in strips of 16 rows (the primitives':
/// whole, by rows). The primitives' (`bpp` 0, a byte `3 << 4 | level`) or
/// minimal-draw's at 8 or 4 bpp (`Ink::aa(3)`), all by `draw`.
///
/// # Safety
/// `buf` points to 240 × 240 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_line_step(c: i32, bpp: i32, buf: *mut u8) {
    let buf = unsafe { core::slice::from_raw_parts_mut(buf, 240 * 240) };
    match bpp {
        0 => line_old(c, buf),
        8 => line_new::<8>(c, buf),
        _ => line_new::<4>(c, buf),
    }
}

/// The ends of case `c`, doubled; its width.
fn line_case(c: i32) -> (i32, i32, i32, i32, i32) {
    const ENDS: [(i32, i32); 4] = [(441, 241), (414, 141), (382, 100), (309, 53)];
    let (ex, ey) = ENDS[(c / 3) as usize];
    (241, 241, ex, ey, [2, 8, 16][(c % 3) as usize])
}

/// Line `k` of the fan: every 15°, from radius 24 to 112, widths 1, 2, 3,
/// 5, 8, 12; doubled.
pub fn fan(k: i32) -> (i32, i32, i32, i32, i32) {
    let (s, c) = (primitives::math::sin(60 * k), primitives::math::cos(60 * k));
    let at = |r: i32| (240 + (2 * r * c + 16384) / 32768, 240 - (2 * r * s + 16384) / 32768);
    let ((ax, ay), (bx, by)) = (at(24), at(112));
    (ax, ay, bx, by, [1, 2, 3, 5, 8, 12][k as usize % 6])
}

#[inline(never)]
fn line_old(c: i32, buf: &mut [u8]) {
    use primitives::line::Line;
    if c == 13 {
        for k in 0..24 {
            let (ax, ay, bx, by, w) = fan(k);
            Line::new(ax, ay, bx, by, w, 3).draw(buf, 240, 240);
        }
        return;
    }
    let (ax, ay, bx, by, w) = line_case(if c >= 12 { 10 } else { c });
    let l = Line::new(ax, ay, bx, by, w, 3);
    if c == 14 {
        l.rows(buf, 240, 240);
    } else {
        l.draw(buf, 240, 240);
    }
}

#[inline(never)]
fn line_new<const BPP: u32>(c: i32, buf: &mut [u8]) {
    match c {
        13 => line_fan::<BPP>(buf),
        12 | 14 => line_strips::<BPP>(c == 14, buf),
        _ => line_one::<BPP>(c, buf),
    }
}

const LINE_INK: minimal_draw::ink::Ink = minimal_draw::ink::Ink::aa(3);

#[inline(never)]
fn line_one<const BPP: u32>(c: i32, buf: &mut [u8]) {
    let (ax, ay, bx, by, w) = line_case(c);
    minimal_draw::line::Line::new(ax, ay, bx, by, w).draw(&mut minimal_draw::ink::Frame::<BPP, 240, 240>::new(buf), &LINE_INK);
}

#[inline(never)]
fn line_fan<const BPP: u32>(buf: &mut [u8]) {
    let f = &mut minimal_draw::ink::Frame::<BPP, 240, 240>::new(buf);
    for k in 0..24 {
        let (ax, ay, bx, by, w) = fan(k);
        minimal_draw::line::Line::new(ax, ay, bx, by, w).draw(f, &LINE_INK);
    }
}

/// The line at 70°, width 8, in strips of 16 rows: by `draw` (columns),
/// or (`rows`) by rows.
#[inline(never)]
fn line_strips<const BPP: u32>(rows: bool, buf: &mut [u8]) {
    use minimal_draw::ink::Frame;
    let (ax, ay, bx, by, w) = line_case(10);
    let l = minimal_draw::line::Line::new(ax, ay, bx, by, w);
    for (k, s) in buf.chunks_mut(Frame::<BPP, 240, 16>::LEN).take(15).enumerate() {
        let f = &mut Frame::<BPP, 240, 16>::strip(s, 16 * k as i32);
        if rows {
            l.rows(f, &LINE_INK);
        } else {
            l.draw(f, &LINE_INK);
        }
    }
}

/// The bench of the slab (step 3 of the port): the cases of
/// ../bench/slab_cases.rs.
#[allow(dead_code)]
mod slab {
    include!("../../bench/slab_cases.rs");
}

/// Case `c` of the slab's bench at `bpp`: 0 the primitives' slab and
/// trace, 8 and 4 minimal-draw's.
///
/// # Safety
/// `buf` points to 240 × 240 bytes; `rs_trace_setup` called.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_slab_step(c: i32, bpp: i32, buf: *mut u8) {
    let buf = unsafe { core::slice::from_raw_parts_mut(buf, 240 * 240) };
    let t = unsafe { &*core::ptr::addr_of!(TRACES) };
    match bpp {
        0 => slab::old(c as usize, &t[0], buf),
        8 => slab::new::<8>(c as usize, &t[0], buf),
        _ => slab::new::<4>(c as usize, &t[0], buf),
    }
}

/// The bench of the arc (step 4 of the port): the cases of
/// ../bench/arc_cases.rs.
#[allow(dead_code)]
mod arc {
    include!("../../bench/arc_cases.rs");
}

/// Case `c` of the arc's bench at `bpp`: 0 the primitives' ring and dial,
/// 8 and 4 minimal-draw's.
///
/// # Safety
/// `buf` points to 240 × 240 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_arc_step(c: i32, bpp: i32, buf: *mut u8) {
    let buf = unsafe { core::slice::from_raw_parts_mut(buf, 240 * 240) };
    match bpp {
        0 => arc::old(c as usize, buf),
        8 => arc::new::<8>(c as usize, buf),
        _ => arc::new::<4>(c as usize, buf),
    }
}

/// The bench of the arc replaced: the old arc against the new, the cases
/// of ../bench/arc_watch_cases.rs.
#[allow(dead_code)]
mod arcw {
    include!("../../bench/arc_old.rs");
    include!("../../bench/arc_watch_cases.rs");
}

/// Case `c` of the arc replaced, `var`: 0 the old arc at 8 bpp, 1 at 4
/// bpp, 2 the new arc at 8 bpp, 3 at 4 bpp.
///
/// # Safety
/// `buf` points to 240 × 240 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_arcw_step(c: i32, var: i32, buf: *mut u8) {
    let buf = unsafe { core::slice::from_raw_parts_mut(buf, 240 * 240) };
    match var {
        0 => arcw::old::<8>(c as usize, buf),
        1 => arcw::old::<4>(c as usize, buf),
        2 => arcw::new::<8>(c as usize, buf),
        _ => arcw::new::<4>(c as usize, buf),
    }
}

/// The bench of text (step 2 of the port): the cases of
/// ../bench/text_cases.rs, the font of the Sunton's bench.
#[allow(dead_code)]
mod text {
    include!("../../bench/sunton/src/menu_font.rs");
    include!("../../bench/text_cases.rs");
}

/// Case `c` of the text's bench at `bpp`: 0 minimal-ui's `Canvas` at 2 bpp,
/// 8 and 4 minimal-draw's.
///
/// # Safety
/// `buf` points to 240 × 240 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rs_text_step(c: i32, bpp: i32, buf: *mut u8) {
    let buf = unsafe { core::slice::from_raw_parts_mut(buf, 240 * 240) };
    match bpp {
        0 => text::old(c as usize, buf),
        8 => text::new::<8>(c as usize, buf),
        _ => text::new::<4>(c as usize, buf),
    }
}

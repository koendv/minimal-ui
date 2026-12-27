// The cases of the bench of minimal-draw's writes (step 0 of the port,
// CLUT-ENGINE-PLAN.md), for the Nucleo (ffi/src/lib.rs, rs_ink_*) and the
// Sunton (bench/sunton, key w): included by both. A frame of 240 x 240.
//
// Cases, `INK_CASES` of them; per case the pixels it covers, `ink_pixels`:
//  0, 1   fill, whole rows, 8 and 4 bpp
//  2, 3   fill, short runs (1, 2, 3, 16, 17 pixels, either parity)
//  4, 5   raise, level 2 of an anti-aliased ink, short runs, over the background
//  6, 7   raise, the same over the ink's full colour: nothing written
//  8, 9   raise, level 1, whole rows, over the background
//  10, 11 vfill, whole columns
//  12, 13 vraise, level 2, whole columns, over the background
//  14, 15 the short runs, fill and raise, into a strip far off: nothing drawn
//  16     the primitives' raise today (a byte `pair << 4 | level`), short runs
//  17     the same, whole rows
//  18, 19 the frame expanded through the CLUT to RGB565, row by row, 8 and 4 bpp
//  20, 21 the same to RGB444, two pixels in three bytes
//  22     nothing: the cost of the call

use minimal_draw::ink::{Frame, Ink};

pub const INK_W: usize = 240;
pub const INK_H: usize = 240;
pub const INK_CASES: usize = 23;
pub const INK_FRAME: usize = INK_W * INK_H;

type F8<'a> = Frame<'a, 8, INK_W, INK_H>;
type F4<'a> = Frame<'a, 4, INK_W, INK_H>;

const AA: Ink = Ink::aa(4);
const RUNS: [i32; 5] = [1, 2, 3, 16, 17];

/// The short runs of row `y`: lengths 1, 2, 3, 16, 17 in turn, 3 pixels
/// apart, the first at x = y & 1.
#[inline(always)]
fn short_runs(y: i32, mut run: impl FnMut(i32, i32)) {
    let (mut x, mut k) = (y & 1, 0);
    loop {
        let b = x + RUNS[k] - 1;
        if b >= INK_W as i32 {
            return;
        }
        run(x, b);
        x = b + 4;
        k = if k == 4 { 0 } else { k + 1 };
    }
}

/// The pixels of the short runs of a frame.
fn short_pixels() -> u32 {
    let mut n = 0;
    for y in 0..INK_H as i32 {
        short_runs(y, |a, b| n += (b - a + 1) as u32);
    }
    n
}

/// The pixels case `c` writes or passes over.
pub fn ink_pixels(c: usize) -> u32 {
    match c {
        2..=7 | 14..=16 => short_pixels(),
        22 => 0,
        _ => INK_FRAME as u32,
    }
}

/// The frame before case `c`, not timed: the ink's full colour for 6 and 7,
/// else the background, 0.
pub fn ink_prep(c: usize, buf: &mut [u8]) {
    let v = match c {
        6 => AA.base(),
        7 => AA.base() << 4 | AA.base(),
        _ => 0,
    };
    buf.fill(v);
}

/// The primitives' raise today: a byte `pair << 4 | level`, the higher
/// level kept.
#[inline(always)]
fn raise_old(row: &mut [u8], a: i32, b: i32, v: u8) {
    if a > b {
        return;
    }
    for p in &mut row[a as usize..=b as usize] {
        if v & 15 > *p & 15 {
            *p = v;
        }
    }
}

/// A CLUT of 256 RGB565 entries, the bytes in the order sent.
static CLUT565: [u16; 256] = {
    let mut t = [0u16; 256];
    let mut i = 0;
    while i < 256 {
        let v = (i as u16).wrapping_mul(0x9E37);
        t[i] = v.swap_bytes();
        i += 1;
    }
    t
};

/// A CLUT of 256 RGB444 entries, 12 bits.
static CLUT444: [u16; 256] = {
    let mut t = [0u16; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = (i as u16).wrapping_mul(0x9E37) & 0x0FFF;
        i += 1;
    }
    t
};

/// A row of the frame to RGB565: 2 bytes a pixel.
#[inline(never)]
fn expand565<const BPP: u32>(row: &[u8], out: &mut [u16; INK_W]) {
    if BPP == 8 {
        for (o, &p) in out.iter_mut().zip(row) {
            *o = CLUT565[p as usize];
        }
    } else {
        for (o, &p) in out.chunks_exact_mut(2).zip(row) {
            o[0] = CLUT565[(p >> 4) as usize];
            o[1] = CLUT565[(p & 15) as usize];
        }
    }
}

/// A row of the frame to RGB444: two pixels in three bytes.
#[inline(never)]
fn expand444<const BPP: u32>(row: &[u8], out: &mut [u8; INK_W * 3 / 2]) {
    let pair = |o: &mut [u8], a: u16, b: u16| {
        o[0] = (a >> 4) as u8;
        o[1] = ((a << 4) | (b >> 8)) as u8;
        o[2] = b as u8;
    };
    if BPP == 8 {
        for (o, p) in out.chunks_exact_mut(3).zip(row.chunks_exact(2)) {
            pair(o, CLUT444[p[0] as usize], CLUT444[p[1] as usize]);
        }
    } else {
        for (o, &p) in out.chunks_exact_mut(3).zip(row) {
            pair(o, CLUT444[(p >> 4) as usize], CLUT444[(p & 15) as usize]);
        }
    }
}

macro_rules! case {
    ($name:ident, $buf:ident, $body:block) => {
        #[inline(never)]
        pub fn $name($buf: &mut [u8]) $body
    };
}

case!(ink_fill_rows8, buf, {
    let mut f = F8::new(buf);
    (0..INK_H as i32).for_each(|y| f.fill(y, 0, INK_W as i32 - 1, &AA));
});
case!(ink_fill_rows4, buf, {
    let mut f = F4::new(buf);
    (0..INK_H as i32).for_each(|y| f.fill(y, 0, INK_W as i32 - 1, &AA));
});
case!(ink_fill_short8, buf, {
    let mut f = F8::new(buf);
    (0..INK_H as i32).for_each(|y| short_runs(y, |a, b| f.fill(y, a, b, &AA)));
});
case!(ink_fill_short4, buf, {
    let mut f = F4::new(buf);
    (0..INK_H as i32).for_each(|y| short_runs(y, |a, b| f.fill(y, a, b, &AA)));
});
case!(ink_raise_short8, buf, {
    let mut f = F8::new(buf);
    (0..INK_H as i32).for_each(|y| short_runs(y, |a, b| f.raise(y, a, b, 2, &AA)));
});
case!(ink_raise_short4, buf, {
    let mut f = F4::new(buf);
    (0..INK_H as i32).for_each(|y| short_runs(y, |a, b| f.raise(y, a, b, 2, &AA)));
});
case!(ink_raise_rows8, buf, {
    let mut f = F8::new(buf);
    (0..INK_H as i32).for_each(|y| f.raise(y, 0, INK_W as i32 - 1, 1, &AA));
});
case!(ink_raise_rows4, buf, {
    let mut f = F4::new(buf);
    (0..INK_H as i32).for_each(|y| f.raise(y, 0, INK_W as i32 - 1, 1, &AA));
});
case!(ink_vfill8, buf, {
    let mut f = F8::new(buf);
    (0..INK_W as i32).for_each(|x| f.vfill(x, 0, INK_H as i32 - 1, &AA));
});
case!(ink_vfill4, buf, {
    let mut f = F4::new(buf);
    (0..INK_W as i32).for_each(|x| f.vfill(x, 0, INK_H as i32 - 1, &AA));
});
case!(ink_vraise8, buf, {
    let mut f = F8::new(buf);
    (0..INK_W as i32).for_each(|x| f.vraise(x, 0, INK_H as i32 - 1, 2, &AA));
});
case!(ink_vraise4, buf, {
    let mut f = F4::new(buf);
    (0..INK_W as i32).for_each(|x| f.vraise(x, 0, INK_H as i32 - 1, 2, &AA));
});
case!(ink_off8, buf, {
    // the strip's row opaque: not folded with the rows of the calls
    let mut f = F8::strip(buf, core::hint::black_box(1000));
    (0..INK_H as i32).for_each(|y| {
        short_runs(y, |a, b| {
            f.fill(y, a, b, &AA);
            f.raise(y, a, b, 2, &AA);
        })
    });
});
case!(ink_off4, buf, {
    let mut f = F4::strip(buf, core::hint::black_box(1000));
    (0..INK_H as i32).for_each(|y| {
        short_runs(y, |a, b| {
            f.fill(y, a, b, &AA);
            f.raise(y, a, b, 2, &AA);
        })
    });
});
case!(ink_old_short, buf, {
    for (y, row) in buf.chunks_exact_mut(INK_W).enumerate() {
        short_runs(y as i32, |a, b| raise_old(row, a, b, 0x42));
    }
});
case!(ink_old_rows, buf, {
    for row in buf.chunks_exact_mut(INK_W) {
        raise_old(row, 0, INK_W as i32 - 1, 0x41);
    }
});
case!(ink_expand565_8, buf, {
    let mut out = [0u16; INK_W];
    for row in buf.chunks_exact(INK_W) {
        expand565::<8>(row, &mut out);
        core::hint::black_box(&out);
    }
});
case!(ink_expand565_4, buf, {
    let mut out = [0u16; INK_W];
    for row in buf[..INK_FRAME / 2].chunks_exact(INK_W / 2) {
        expand565::<4>(row, &mut out);
        core::hint::black_box(&out);
    }
});
case!(ink_expand444_8, buf, {
    let mut out = [0u8; INK_W * 3 / 2];
    for row in buf.chunks_exact(INK_W) {
        expand444::<8>(row, &mut out);
        core::hint::black_box(&out);
    }
});
case!(ink_expand444_4, buf, {
    let mut out = [0u8; INK_W * 3 / 2];
    for row in buf[..INK_FRAME / 2].chunks_exact(INK_W / 2) {
        expand444::<4>(row, &mut out);
        core::hint::black_box(&out);
    }
});
case!(ink_nothing, buf, {
    core::hint::black_box(buf);
});

/// The cases in order.
pub const INK_FNS: [fn(&mut [u8]); INK_CASES] = [
    ink_fill_rows8,
    ink_fill_rows4,
    ink_fill_short8,
    ink_fill_short4,
    ink_raise_short8,
    ink_raise_short4,
    ink_raise_short8,
    ink_raise_short4,
    ink_raise_rows8,
    ink_raise_rows4,
    ink_vfill8,
    ink_vfill4,
    ink_vraise8,
    ink_vraise4,
    ink_off8,
    ink_off4,
    ink_old_short,
    ink_old_rows,
    ink_expand565_8,
    ink_expand565_4,
    ink_expand444_8,
    ink_expand444_4,
    ink_nothing,
];

/// The names of the cases, for the report.
#[allow(dead_code)]
pub const INK_NAMES: [&str; INK_CASES] = [
    "fill, rows, 8",
    "fill, rows, 4",
    "fill, short, 8",
    "fill, short, 4",
    "raise, short, 8",
    "raise, short, 4",
    "raise, short, kept, 8",
    "raise, short, kept, 4",
    "raise, rows, 8",
    "raise, rows, 4",
    "vfill, 8",
    "vfill, 4",
    "vraise, 8",
    "vraise, 4",
    "off the strip, 8",
    "off the strip, 4",
    "today's raise, short",
    "today's raise, rows",
    "expand RGB565, 8",
    "expand RGB565, 4",
    "expand RGB444, 8",
    "expand RGB444, 4",
    "nothing",
];

/// The RAM of the writes: a frame (the reference and `y0`), an ink.
pub fn ink_ram() -> (usize, usize) {
    (core::mem::size_of::<F8<'static>>(), core::mem::size_of::<Ink>())
}

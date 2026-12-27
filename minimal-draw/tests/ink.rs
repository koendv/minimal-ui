//! The pixel writes at 4 and 8 bpp: the nibble order, the clipping, the
//! levels and the inks, the overlap of inks; `fill` against `put` pixel by
//! pixel, `raise` against `put_level`; the frame and its strips; the same
//! picture at both depths. `cargo test`.
use minimal_draw::ink::{Ink, fill, get, level, put, put_level, raise, row_bytes, width};

struct Rng(u32);
impl Rng {
    fn next(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) % n
    }
}

#[test]
fn sizes() {
    assert_eq!(row_bytes::<8>(240), 240);
    assert_eq!(row_bytes::<4>(240), 120);
    assert_eq!(row_bytes::<4>(7), 4);
    assert_eq!(width::<8>(240), 240);
    assert_eq!(width::<4>(120), 240);
}

/// The left pixel in the high nibble, as LVGL's I4.
#[test]
fn nibble_order() {
    let mut row = [0u8; 2];
    for (x, i) in [0xA, 0x5, 0x3, 0xC].into_iter().enumerate() {
        put::<4>(&mut row, x as i32, i);
    }
    assert_eq!(row, [0xA5, 0x3C]);
    assert_eq!((0..4).map(|x| get::<4>(&row, x)).collect::<Vec<_>>(), [0xA, 0x5, 0x3, 0xC]);
}

/// A write keeps the other nibble of its byte.
#[test]
fn neighbour_kept() {
    let mut row = [0x96u8];
    put::<4>(&mut row, 0, 0x1);
    assert_eq!(row, [0x16]);
    put::<4>(&mut row, 1, 0xF);
    assert_eq!(row, [0x1F]);
}

const S1: Ink = Ink::solid(1);
const A1: Ink = Ink::aa(1);

/// Off the row: nothing written, no panic.
#[test]
fn clipped() {
    let mut r8 = [7u8; 6];
    let mut r4 = [0x77u8; 3];
    for x in [i32::MIN, -2, -1, 6, 7, 1000, i32::MAX] {
        put::<8>(&mut r8, x, 1);
        put::<4>(&mut r4, x, 1);
        fill::<8>(&mut r8, x, x, &S1);
        fill::<4>(&mut r4, x, x, &S1);
        raise::<8>(&mut r8, x, x, 1, &A1);
        raise::<4>(&mut r4, x, x, 2, &A1);
    }
    fill::<8>(&mut r8, 6, i32::MAX, &S1);
    fill::<4>(&mut r4, 6, i32::MAX, &S1);
    fill::<8>(&mut r8, i32::MIN, -1, &S1);
    fill::<4>(&mut r4, i32::MIN, -1, &S1);
    fill::<8>(&mut r8, 4, 2, &S1);
    fill::<4>(&mut r4, 4, 2, &S1);
    raise::<8>(&mut r8, i32::MIN, -1, 1, &A1);
    raise::<4>(&mut r4, 6, i32::MAX, 2, &A1);
    assert_eq!(r8, [7; 6]);
    assert_eq!(r4, [0x77; 3]);
}

/// On the background: level 0 and above 3 not drawn; an anti-aliased ink's
/// levels 1, 2, 3 its indices base + 2, base + 1, base; a solid ink's
/// levels 2 and 3 its base, level 1 not drawn.
#[test]
fn levels() {
    levels_at::<4>();
    levels_at::<8>();
    assert_eq!(Ink::aa(9).base(), 9);
    assert!(Ink::aa(9).is_aa() && !Ink::solid(9).is_aa());
}

fn levels_at<const BPP: u32>() {
    for (ink, want) in [(Ink::aa(4), [0, 6, 5, 4, 0, 0]), (Ink::solid(4), [0, 0, 4, 4, 0, 0])] {
        let mut row = [0u8; 8];
        for (x, l) in [0u8, 1, 2, 3, 4, 255].into_iter().enumerate() {
            put_level::<BPP>(&mut row, x as i32, l, &ink);
        }
        let got: Vec<u8> = (0..6).map(|x| get::<BPP>(&row, x)).collect();
        assert_eq!(got, want, "bpp {BPP}, {ink:?}");
    }
}

/// An anti-aliased ink over its own pixels keeps the higher level; over any
/// other index, the last write wins; level 3 always written. A solid ink
/// always writes its levels 2 and 3. The rule of `Ink::index`, at both
/// depths, every old index and level.
#[test]
fn overlap() {
    overlap_at::<4>();
    overlap_at::<8>();
}

fn overlap_at<const BPP: u32>() {
    let max = if BPP == 4 { 16u8 } else { 255 };
    for ink in [Ink::aa(0), Ink::aa(5), Ink::aa(13), Ink::solid(0), Ink::solid(7)] {
        let b = ink.base();
        for old in 0..max {
            for level in 0..=4u8 {
                let want = if level == 0 || level > 3 || (!ink.is_aa() && level == 1) {
                    old
                } else if !ink.is_aa() || level == 3 {
                    b
                } else if (b..b + 3).contains(&old) && 3 - (old - b) >= level {
                    // the same ink, at a level as high or higher: kept
                    old
                } else {
                    b + 3 - level
                };
                let mut row = [0u8; 2];
                put::<BPP>(&mut row, 1, old);
                put::<BPP>(&mut row, 0, 0xA);
                put_level::<BPP>(&mut row, 1, level, &ink);
                assert_eq!(get::<BPP>(&row, 1), want, "bpp {BPP}, {ink:?}, old {old}, level {level}");
                assert_eq!(get::<BPP>(&row, 0), 0xA, "the neighbour");
            }
        }
    }
}

/// A trace's joint: two segments of one ink over each other, in either
/// order, keep the higher level everywhere; a second ink over them takes
/// the pixels it draws, the last write.
#[test]
fn joint() {
    let ink = Ink::aa(4);
    // the levels of two overlapping edges along a row
    let a = [1u8, 2, 3, 3, 2, 1, 0, 0];
    let b = [0u8, 0, 1, 2, 3, 2, 1, 0];
    let max: Vec<u8> = a.iter().zip(&b).map(|(&p, &q)| p.max(q)).collect();
    for (first, second) in [(a, b), (b, a)] {
        let mut row = [0u8; 8];
        for levels in [first, second] {
            for (x, &l) in levels.iter().enumerate() {
                put_level::<8>(&mut row, x as i32, l, &ink);
            }
        }
        let levels: Vec<u8> = row.iter().map(|&p| if p == 0 { 0 } else { 3 - (p - 4) }).collect();
        assert_eq!(levels, max);
        let other = Ink::aa(8);
        put_level::<8>(&mut row, 3, 1, &other);
        assert_eq!(row[3], 10, "another ink's edge over the core: the last write");
    }
}

/// The level of a coverage: the nearest of 0, 1/3, 2/3, 1.
#[test]
fn coverage() {
    for c in 0..=255u8 {
        let best = (0..=3u8).min_by_key(|&l| (255 * l as i32 - 3 * c as i32).abs()).unwrap();
        assert_eq!(level(c), best, "coverage {c}");
    }
}

/// `fill` equals `put` over every span, every width, from any start.
#[test]
fn fill_as_put() {
    fill_as_put_at::<4>();
    fill_as_put_at::<8>();
}

fn fill_as_put_at<const BPP: u32>() {
    let mut g = Rng(1);
    for bytes in 1..=10 {
        let w = width::<BPP>(bytes) as i32;
        for a in -3..w + 3 {
            for b in -3..w + 3 {
                let start: Vec<u8> = (0..bytes).map(|_| g.next(256) as u8).collect();
                let i = g.next(16) as u8;
                let (mut got, mut want) = (start.clone(), start.clone());
                fill::<BPP>(&mut got, a, b, &Ink::solid(i));
                (a..=b).for_each(|x| put::<BPP>(&mut want, x, i));
                assert_eq!(got, want, "bpp {BPP}, {bytes} bytes, {a}..={b}");
            }
        }
    }
}

/// The same writes at 4 and 8 bpp, indices below 16: the same picture.
#[test]
fn same_picture() {
    let mut g = Rng(2);
    for w in [1usize, 2, 7, 8, 31, 240] {
        let mut r8 = vec![0u8; row_bytes::<8>(w)];
        let mut r4 = vec![0u8; row_bytes::<4>(w)];
        for _ in 0..2000 {
            let x = g.next(w as u32 + 8) as i32 - 4;
            let i = g.next(16) as u8;
            match g.next(4) {
                0 => {
                    put::<8>(&mut r8, x, i);
                    put::<4>(&mut r4, x, i);
                }
                1 => {
                    let ink = if g.next(2) == 0 { Ink::aa(g.next(14) as u8) } else { Ink::solid(i) };
                    let l = g.next(5) as u8;
                    put_level::<8>(&mut r8, x, l, &ink);
                    put_level::<4>(&mut r4, x, l, &ink);
                }
                2 => {
                    let b = (x + g.next(40) as i32).min(w as i32 - 1);
                    fill::<8>(&mut r8, x, b, &Ink::solid(i));
                    fill::<4>(&mut r4, x, b, &Ink::solid(i));
                }
                _ => {
                    // the 4 bpp row may hold a pad pixel past w: clip both at w
                    let b = (x + g.next(40) as i32).min(w as i32 - 1);
                    let ink = if g.next(2) == 0 { Ink::aa(g.next(14) as u8) } else { Ink::solid(i) };
                    let l = g.next(5) as u8;
                    raise::<8>(&mut r8, x, b, l, &ink);
                    raise::<4>(&mut r4, x, b, l, &ink);
                }
            }
            if g.next(64) == 0 {
                for x in 0..w {
                    assert_eq!(get::<8>(&r8, x), get::<4>(&r4, x), "width {w}, pixel {x}");
                }
            }
        }
        for x in 0..w {
            assert_eq!(get::<8>(&r8, x), get::<4>(&r4, x), "width {w}, pixel {x}");
        }
    }
}

// ---- the frame ----

use minimal_draw::ink::Frame;

/// A frame of an odd width: at 4 bpp each row ends in an unused nibble.
const FW: usize = 7;
const FH: usize = 5;
/// Bytes after the frame, to see that nothing is written past it.
const GUARD: usize = 4;

#[test]
fn frame_sizes() {
    assert_eq!(Frame::<4, 7, 5>::STRIDE, 4);
    assert_eq!(Frame::<4, 7, 5>::LEN, 20);
    assert_eq!(Frame::<8, 7, 5>::STRIDE, 7);
    assert_eq!(Frame::<4, 240, 180>::LEN, 21600);
    assert_eq!(Frame::<8, 240, 240>::LEN, 57600);
}

#[test]
#[should_panic(expected = "shorter than the frame")]
fn frame_too_short() {
    let mut buf = [0u8; 19];
    Frame::<4, 7, 5>::new(&mut buf);
}

/// Pixel (x, y) of a frame buffer.
fn at<const BPP: u32>(buf: &[u8], x: usize, y: usize) -> u8 {
    get::<BPP>(&buf[y * row_bytes::<BPP>(FW)..], x)
}

/// `Frame::put` and `put_level` against `put` on the row, inside the frame;
/// nothing written outside it, the unused nibble and the guard kept.
fn frame_put_as_row<const BPP: u32>() {
    let stride = row_bytes::<BPP>(FW);
    let len = stride * FH;
    let ink = Ink::aa(3);
    let mut g = Rng(3);
    for y in -3..FH as i32 + 3 {
        for x in -3..FW as i32 + 3 {
            for l in 0..5u8 {
                let start: Vec<u8> = (0..len + GUARD).map(|_| g.next(256) as u8).collect();
                let i = g.next(16) as u8;
                let mut got = start.clone();
                let mut want = start.clone();
                let mut f = Frame::<BPP, FW, FH>::new(&mut got);
                if l == 4 {
                    f.put(x, y, i);
                } else {
                    f.put_level(x, y, l, &ink);
                }
                if (0..FW as i32).contains(&x) && (0..FH as i32).contains(&y) {
                    let row = &mut want[y as usize * stride..][..stride];
                    if l == 4 {
                        put::<BPP>(row, x, i);
                    } else {
                        put_level::<BPP>(row, x, l, &ink);
                    }
                }
                assert_eq!(got, want, "bpp {BPP}, ({x}, {y}), level {l}");
            }
        }
    }
}

#[test]
fn frame_put() {
    frame_put_as_row::<4>();
    frame_put_as_row::<8>();
}

/// `row(y)`: the row's bytes inside the frame, `None` outside.
#[test]
fn frame_row() {
    let mut buf = [0u8; 20];
    let mut f = Frame::<4, 7, 5>::new(&mut buf);
    for y in [-1, 5, 6, i32::MIN, i32::MAX] {
        assert!(f.row(y).is_none(), "row {y}");
    }
    fill::<4>(f.row(2).unwrap(), 0, 6, &Ink::solid(0xA));
    assert_eq!(buf[8..12], [0xAA, 0xAA, 0xAA, 0xA0]);
    assert!(buf[..8].iter().chain(&buf[12..]).all(|&b| b == 0));
}

/// `vfill` against `Frame::put` over every column and every span.
fn vfill_as_put<const BPP: u32>() {
    let len = row_bytes::<BPP>(FW) * FH;
    let mut g = Rng(4);
    for x in -2..FW as i32 + 2 {
        for y0 in -3..FH as i32 + 3 {
            for y1 in -3..FH as i32 + 3 {
                let start: Vec<u8> = (0..len + GUARD).map(|_| g.next(256) as u8).collect();
                let i = g.next(16) as u8;
                let mut got = start.clone();
                let mut want = start.clone();
                Frame::<BPP, FW, FH>::new(&mut got).vfill(x, y0, y1, &Ink::solid(i));
                let mut f = Frame::<BPP, FW, FH>::new(&mut want);
                (y0..=y1).for_each(|y| f.put(x, y, i));
                assert_eq!(got, want, "bpp {BPP}, x {x}, {y0}..={y1}");
            }
        }
    }
}

#[test]
fn frame_vfill() {
    vfill_as_put::<4>();
    vfill_as_put::<8>();
}

/// The same writes into a frame at 4 and 8 bpp: the same picture.
#[test]
fn frame_same_picture() {
    let mut g = Rng(5);
    let mut b8 = vec![0u8; Frame::<8, FW, FH>::LEN];
    let mut b4 = vec![0u8; Frame::<4, FW, FH>::LEN];
    for _ in 0..5000 {
        let (x, y) = (g.next(FW as u32 + 4) as i32 - 2, g.next(FH as u32 + 4) as i32 - 2);
        let i = g.next(16) as u8;
        let mut f8 = Frame::<8, FW, FH>::new(&mut b8);
        let mut f4 = Frame::<4, FW, FH>::new(&mut b4);
        match g.next(4) {
            0 => {
                f8.put(x, y, i);
                f4.put(x, y, i);
            }
            1 => {
                let ink = if g.next(2) == 0 { Ink::aa(g.next(14) as u8) } else { Ink::solid(i) };
                let l = g.next(5) as u8;
                f8.put_level(x, y, l, &ink);
                f4.put_level(x, y, l, &ink);
            }
            2 => {
                let y1 = y + g.next(8) as i32 - 2;
                f8.vfill(x, y, y1, &Ink::solid(i));
                f4.vfill(x, y, y1, &Ink::solid(i));
            }
            _ => {
                // a row fill, clipped at the frame's width by the caller
                let b = (x + g.next(8) as i32).min(FW as i32 - 1);
                if let (Some(r8), Some(r4)) = (f8.row(y), f4.row(y)) {
                    fill::<8>(r8, x, b, &Ink::solid(i));
                    fill::<4>(r4, x, b, &Ink::solid(i));
                }
            }
        }
        for y in 0..FH {
            for x in 0..FW {
                assert_eq!(at::<8>(&b8, x, y), at::<4>(&b4, x, y), "({x}, {y})");
            }
        }
    }
}

/// The inks of the exhaustive tests: anti-aliased at either end of the
/// range of 4 bpp, solid.
const INKS: [Ink; 5] = [Ink::aa(0), Ink::aa(5), Ink::aa(13), Ink::solid(0), Ink::solid(7)];

/// `raise` against `put_level` pixel by pixel: rows of 1 to 4 bytes, every
/// run, from either parity to either parity, over rows of every byte value,
/// every level, every ink of `INKS`.
fn raise_as_put_level_at<const BPP: u32>() {
    for bytes in 1..=4usize {
        let w = width::<BPP>(bytes) as i32;
        for a in -2..w + 2 {
            for b in a - 1..w + 2 {
                for old in 0..=255u8 {
                    for level in 0..=4u8 {
                        for ink in &INKS {
                            let start = vec![old; bytes];
                            let (mut got, mut want) = (start.clone(), start);
                            raise::<BPP>(&mut got, a, b, level, ink);
                            (a..=b).for_each(|x| put_level::<BPP>(&mut want, x, level, ink));
                            assert_eq!(got, want, "bpp {BPP}, {bytes} bytes, {a}..={b}, old {old:#x}, level {level}, {ink:?}");
                        }
                    }
                }
            }
        }
    }
}

/// The same over rows of mixed bytes: the two halves of a byte of
/// different inks and levels.
fn raise_mixed_at<const BPP: u32>() {
    let mut g = Rng(6);
    for bytes in 1..=6usize {
        let w = width::<BPP>(bytes) as i32;
        for a in -2..w + 2 {
            for b in a - 1..w + 2 {
                for _ in 0..200 {
                    // the indices near the inks: kept and overwritten alike
                    let start: Vec<u8> = (0..bytes).map(|_| (g.next(16) as u8) << 4 | g.next(16) as u8).collect();
                    let ink = INKS[g.next(5) as usize];
                    let level = g.next(5) as u8;
                    let (mut got, mut want) = (start.clone(), start);
                    raise::<BPP>(&mut got, a, b, level, &ink);
                    (a..=b).for_each(|x| put_level::<BPP>(&mut want, x, level, &ink));
                    assert_eq!(got, want, "bpp {BPP}, {bytes} bytes, {a}..={b}, level {level}, {ink:?}");
                }
            }
        }
    }
}

#[test]
fn raise_as_put_level() {
    raise_as_put_level_at::<4>();
    raise_as_put_level_at::<8>();
    raise_mixed_at::<4>();
    raise_mixed_at::<8>();
}

/// `vraise` against `Frame::put_level` over every column, every span, every
/// level and ink; the unused nibble and the guard kept.
fn vraise_as_put_level<const BPP: u32>() {
    let len = row_bytes::<BPP>(FW) * FH;
    let mut g = Rng(7);
    for x in -2..FW as i32 + 2 {
        for y0 in -3..FH as i32 + 3 {
            for y1 in -3..FH as i32 + 3 {
                for level in 0..=4u8 {
                    for ink in &INKS {
                        let start: Vec<u8> = (0..len + GUARD).map(|_| g.next(256) as u8).collect();
                        let mut got = start.clone();
                        let mut want = start;
                        Frame::<BPP, FW, FH>::new(&mut got).vraise(x, y0, y1, level, ink);
                        let mut f = Frame::<BPP, FW, FH>::new(&mut want);
                        (y0..=y1).for_each(|y| f.put_level(x, y, level, ink));
                        assert_eq!(got, want, "bpp {BPP}, x {x}, {y0}..={y1}, level {level}, {ink:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn frame_vraise() {
    vraise_as_put_level::<4>();
    vraise_as_put_level::<8>();
}

/// `Frame::fill` and `Frame::raise` against `put_level` pixel by pixel:
/// clipped at the frame's width, the unused nibble of an odd width kept.
fn frame_runs_at<const BPP: u32>() {
    let len = row_bytes::<BPP>(FW) * FH;
    let mut g = Rng(8);
    for y in -2..FH as i32 + 2 {
        for a in -3..FW as i32 + 3 {
            for b in a - 1..FW as i32 + 3 {
                for level in 0..=4u8 {
                    let ink = INKS[g.next(5) as usize];
                    let start: Vec<u8> = (0..len + GUARD).map(|_| g.next(256) as u8).collect();
                    let mut got = start.clone();
                    let mut want = start;
                    let mut f = Frame::<BPP, FW, FH>::new(&mut got);
                    if level == 4 {
                        f.fill(y, a, b, &ink);
                    } else {
                        f.raise(y, a, b, level, &ink);
                    }
                    let mut f = Frame::<BPP, FW, FH>::new(&mut want);
                    (a..=b).for_each(|x| f.put_level(x, y, level.min(3), &ink));
                    assert_eq!(got, want, "bpp {BPP}, y {y}, {a}..={b}, level {level}, {ink:?}");
                }
            }
        }
    }
}

#[test]
fn frame_runs() {
    frame_runs_at::<4>();
    frame_runs_at::<8>();
}

/// A screen of `FW` × 3 `FH` drawn whole, and in three strips of `FH` rows
/// with the same calls, the screen's coordinates: the same bytes. A strip
/// above or below the calls' rows: nothing written.
fn strips_at<const BPP: u32>() {
    const SH: usize = 3 * FH;
    let stride = row_bytes::<BPP>(FW);
    let mut g = Rng(9);
    for _ in 0..300 {
        let calls: Vec<[u32; 6]> =
            (0..40).map(|_| [g.next(6), g.next(FW as u32 + 6), g.next(SH as u32 + 6), g.next(12), g.next(5), g.next(5)]).collect();
        let draw = |f: &mut Call| {
            for c in &calls {
                let (x, y) = (c[1] as i32 - 3, c[2] as i32 - 3);
                f(c[0], x, y, c[3] as i32 - 2, c[4] as u8, &INKS[c[5] as usize]);
            }
        };
        let mut whole = vec![0u8; stride * SH];
        {
            let mut f = Frame::<BPP, FW, SH>::new(&mut whole);
            draw(&mut |op, x, y, n, l, ink| call(&mut f, op, x, y, n, l, ink));
        }
        let mut strips = vec![0u8; stride * SH];
        for (k, s) in strips.chunks_mut(stride * FH).enumerate() {
            let mut f = Frame::<BPP, FW, FH>::strip(s, (k * FH) as i32);
            assert_eq!(f.y0(), (k * FH) as i32);
            draw(&mut |op, x, y, n, l, ink| call(&mut f, op, x, y, n, l, ink));
        }
        assert_eq!(whole, strips, "bpp {BPP}");
        // the calls reach rows -3 to SH + 11
        for y0 in [-3 - FH as i32, SH as i32 + 12, -(1 << 30), 1 << 30] {
            let mut out = vec![0x5Au8; stride * FH];
            let mut f = Frame::<BPP, FW, FH>::strip(&mut out, y0);
            draw(&mut |op, x, y, n, l, ink| call(&mut f, op, x, y, n, l, ink));
            assert!(out.iter().all(|&b| b == 0x5A), "bpp {BPP}, a strip at {y0}");
        }
    }
}

/// A write: `op`, x, y, the run's length less one, the level, the ink.
type Call<'a> = dyn FnMut(u32, i32, i32, i32, u8, &Ink) + 'a;

/// Write `op` of a frame at (x, y), `n` the run's length less one.
fn call<const BPP: u32, const W: usize, const H: usize>(f: &mut Frame<BPP, W, H>, op: u32, x: i32, y: i32, n: i32, l: u8, ink: &Ink) {
    match op {
        0 => f.put(x, y, ink.base()),
        1 => f.put_level(x, y, l, ink),
        2 => f.fill(y, x, x + n, ink),
        3 => f.raise(y, x, x + n, l, ink),
        4 => f.vfill(x, y, y + n, ink),
        _ => f.vraise(x, y, y + n, l, ink),
    }
}

#[test]
fn strips() {
    strips_at::<4>();
    strips_at::<8>();
}

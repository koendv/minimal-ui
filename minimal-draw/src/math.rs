//! Integer arithmetic of the primitives.

/// floor(sqrt(n)), bit by bit.
pub(crate) fn isqrt(mut n: u32) -> u32 {
    let (mut r, mut b) = (0u32, 1u32 << 30);
    while b > n {
        b >>= 2;
    }
    while b != 0 {
        if n >= r + b {
            n -= r + b;
            r = (r >> 1) + b;
        } else {
            r >>= 1;
        }
        b >>= 2;
    }
    r
}

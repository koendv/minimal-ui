//! The chords of the bench's curves, for run_split.sh: per curve, aliased
//! then anti-aliased.
use primitives::bezier::split;

#[test]
fn chords() {
    let curves = [[(20, 180), (120, 120), (220, 180)], [(20, 220), (120, -180), (220, 220)], [(40, 40), (220, 120), (40, 200)], [(100, 100), (140, 80), (150, 130)]];
    let mut s = String::new();
    for [a, b, c] in curves {
        for aa in [false, true] {
            s += &format!(" {}", split(1, a, b, c, aa, &mut [], 0, 0) >> 32);
        }
    }
    println!("chords:{s}");
}

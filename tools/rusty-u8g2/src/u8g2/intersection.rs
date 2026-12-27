// SPDX-License-Identifier: BSD-2-Clause
// Copyright (c) 2016, olikraus@gmail.com
// Copyright (c) 2026 Koen De Vleeschauwer (the port)

//! csrc/u8g2_intersection.c of u8g2, d6c8499c: the version with asymmetric
//! boundaries (OLD_VERSION_WITH_SYMETRIC_BOUNDARIES is not defined).

use super::{U8g2, U8g2Uint};

/// u8g2_intersection.c, u8g2_is_intersection_decision_tree(): 1 if the
/// range v0 .. v1 intersects a0 .. a1. a1 and v1 are excluded; v0 == v1 is
/// not supported and returns 1. v0 > v1 is a range that wraps around and
/// returns 1.
pub fn u8g2_is_intersection_decision_tree(a0: U8g2Uint, a1: U8g2Uint, v0: U8g2Uint, v1: U8g2Uint) -> u8 {
    if v0 < a1 {
        // v0 <= a1
        if v1 > a0 {
            // v1 >= a0
            1
        } else if v0 > v1 {
            // v0 > v1
            1
        } else {
            0
        }
    } else if v1 > a0 {
        // v1 >= a0
        if v0 > v1 {
            // v0 > v1
            1
        } else {
            0
        }
    } else {
        0
    }
}

/// u8g2_intersection.c, u8g2_IsIntersection(): upper limits are not included
/// (asymmetric boundaries)
pub fn u8g2_is_intersection(u8g2: &U8g2, x0: U8g2Uint, y0: U8g2Uint, x1: U8g2Uint, y1: U8g2Uint) -> u8 {
    if u8g2_is_intersection_decision_tree(u8g2.user_y0, u8g2.user_y1, y0, y1) == 0 {
        return 0;
    }
    u8g2_is_intersection_decision_tree(u8g2.user_x0, u8g2.user_x1, x0, x1)
}

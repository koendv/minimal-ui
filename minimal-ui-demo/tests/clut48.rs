// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The CLUTs of 4 and 8 bpp against the clut of 2 bpp they come from, in
//! both themes and both formats: every entry, the inks of a role and its
//! background where CLUT-ENGINE-PLAN.md ("Step 4, the menu, agreed", 6)
//! puts them.

use minimal_ui::clut::{clut_4, clut_8, ROWS_4};
use minimal_ui::default_theme as theme;
use minimal_ui::{roles, Clut};

const THEMES: [&Clut; 4] = [&theme::LIGHT_444, &theme::DARK_444, &theme::LIGHT_565, &theme::DARK_565];

#[test]
fn eight() {
    for c in THEMES {
        let e = clut_8(c);
        for r in 0..16 {
            for code in 0..4 {
                assert_eq!(e[4 * r + 3 - code], c[r][code], "role {r} code {code}");
            }
        }
        // the content's ink: full, 2/3, 1/3 from 4r, its background at 4r + 3
        let r = roles::CONTENT as usize;
        assert_eq!([e[4 * r], e[4 * r + 1], e[4 * r + 2], e[4 * r + 3]], [c[r][3], c[r][2], c[r][1], c[r][0]]);
    }
}

#[test]
fn four() {
    assert_eq!(ROWS_4, [roles::CONTENT, roles::INVERTED, roles::INVERTED_CORNER, roles::EDIT]);
    for c in THEMES {
        let e = clut_4(c);
        for (k, &r) in ROWS_4.iter().enumerate() {
            for code in 0..4 {
                assert_eq!(e[4 * k + 3 - code], c[r as usize][code], "row {k} code {code}");
            }
        }
        // the focus bar's fill, the full of its edge's ink: one colour
        assert_eq!(e[4 + 3], e[8]);
    }
}

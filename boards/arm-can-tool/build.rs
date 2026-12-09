// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

// The fonts of arm_can_tool's menus, slimmed to the characters of its
// forms, by minimal-ui-fonts's build step: OUT_DIR/fonts.rs with TEXT (both
// user interfaces, English and Chinese, are in one forms file) and
// ICON_FONT. The fonts are downloaded once, pinned, into ~/.cache/minimal-ui.
// And the build date, as C's __DATE__ ("Nov 20 2026"): BUILD_DATE.
use minimal_ui_fonts::step::{fonts, Step, UiFont};
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    fonts(&Step {
        uis: &[UiFont { name: "TEXT", forms: &["../../minimal-ui-demo/demo/arm_can_tool.rs".as_ref()], font: None }],
        ..Default::default()
    })
    .unwrap_or_else(|e| panic!("{e}"));
    let days = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() / 86400;
    let (y, m, d) = civil(days as i64);
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    println!("cargo:rustc-env=BUILD_DATE={} {d:2} {y}", MONTHS[m as usize - 1]);
}

/// year, month, day of the days since 1970-01-01 (Howard Hinnant's
/// civil_from_days)
fn civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m, d)
}

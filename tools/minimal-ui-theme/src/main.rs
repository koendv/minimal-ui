// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! minimal-ui-theme: the cluts of a theme for minimal-ui, from a TOML file
//! to a Rust file. Run by hand, not in the build: the crate includes the
//! Rust file as it is, `minimal-ui/themes/default.rs`, or the file that the
//! variable MINIMAL_UI_THEME names (DESIGN.md, Colours).
//!
//!     minimal-ui-theme [-o THEME.rs] THEME.toml
//!
//! The file: the sections `[light]` and `[dark]`, each optional (a section
//! left out is the default theme's, `minimal-ui/themes/default.toml`). A
//! section gives every role, `role = ["#FOREGROUND", "#BACKGROUND"]`:
//! status, title, content, back, focus, edit, button, and slider, its
//! marker and its track. Derived, unless given: the corners of the bars
//! (focus_corner, edit_corner, button_corner), the bar's background on the
//! content background; the slider's screen, the content background.
//!
//! The colours of a role, code 0 the background, 3 the foreground, 1 and 2
//! blends at a third and two thirds: the formula of mui_2bpp (src/u8g2.h,
//! U8G2_ROLE_WORDS), mixed in linear light: c^gamma per channel, mixed,
//! back with the power 1/gamma; gamma 2.2 for light text on a darker
//! background, 1.0 for dark text on a lighter one (the lighter by
//! luminance, Rec. 709 weights on the 8-bit values); rounded to RGB444, and
//! to RGB565 (LIGHT_444, DARK_444; LIGHT_565, DARK_565): the same blends, rounded to 5, 6 and 5
//! bits.
//!
//! The contrasts are checked, APCA Lc, the lowest of RGB888, RGB565 and
//! RGB444: a warning below the threshold, the file written all the same.
//! So are the joins of the corners given: the inside the bar's background,
//! the outside the content background, as the panel shows them.
//! An error (the TOML, a role missing or unknown, a colour): no file, exit
//! code 1.

use std::process::exit;

const USAGE: &str = "usage: minimal-ui-theme [-o THEME.rs] THEME.toml";

/// the default theme: the sections a file leaves out
const DEFAULT: &str = include_str!("../../../minimal-ui/themes/default.toml");

const GAMMA: f64 = 2.2;
const GAMMA_DARK: f64 = 1.0;

// roles, as minimal-ui/src/roles.rs
const CONTENT: usize = 0;
const TITLE: usize = 1;
const BACK: usize = 2;
const STATUS: usize = 3;
const INVERTED: usize = 4;
const EDIT: usize = 5;
const BUTTON: usize = 6;
const SLIDER: usize = 7;
const INVERTED_CORNER: usize = 8;
const EDIT_CORNER: usize = 9;
const BUTTON_CORNER: usize = 10;

/// the roles of a section, by their names in the file
const ROLES: [(&str, usize); 8] = [
    ("status", STATUS),
    ("title", TITLE),
    ("content", CONTENT),
    ("back", BACK),
    ("focus", INVERTED),
    ("edit", EDIT),
    ("button", BUTTON),
    ("slider", SLIDER),
];

/// the corner roles, optional: the name, the role, the role of the bar
const CORNERS: [(&str, usize, usize); 3] =
    [("focus_corner", INVERTED_CORNER, INVERTED), ("edit_corner", EDIT_CORNER, EDIT), ("button_corner", BUTTON_CORNER, BUTTON)];

/// a foreground and a background, RGB888; the slider's: the marker, the track
type Pair = (u32, u32);

/// the 11 roles of a theme, by role
type Roles = [Pair; 11];

fn die(msg: &str) -> ! {
    eprintln!("minimal-ui-theme: {msg}");
    exit(1)
}

fn colour(v: &toml::Value, at: &str) -> Result<u32, String> {
    let s = v.as_str().ok_or_else(|| format!("{at}: a colour is a string, \"#RRGGBB\""))?;
    let hex = s.strip_prefix('#').filter(|h| h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()));
    let hex = hex.ok_or_else(|| format!("{at}: {s:?} is not a colour, \"#RRGGBB\""))?;
    Ok(u32::from_str_radix(hex, 16).unwrap())
}

fn pair(v: &toml::Value, at: &str) -> Result<Pair, String> {
    match v.as_array().map(|a| a.as_slice()) {
        Some([f, b]) => Ok((colour(f, at)?, colour(b, at)?)),
        _ => Err(format!("{at}: two colours, [\"#FOREGROUND\", \"#BACKGROUND\"]")),
    }
}

/// the roles of the section [name]: every role given, the corners derived
/// unless given
fn section(t: &toml::Table, name: &str) -> Result<Roles, String> {
    for key in t.keys() {
        if !ROLES.iter().any(|r| r.0 == key) && !CORNERS.iter().any(|c| c.0 == key) {
            let names: Vec<&str> = ROLES.iter().map(|r| r.0).chain(CORNERS.iter().map(|c| c.0)).collect();
            return Err(format!("[{name}] {key}: not a role; the roles: {}", names.join(", ")));
        }
    }
    let mut r: Roles = [(0, 0); 11];
    let mut missing = Vec::new();
    for (key, role) in ROLES {
        match t.get(key) {
            Some(v) => r[role] = pair(v, &format!("[{name}] {key}"))?,
            None => missing.push(key),
        }
    }
    if !missing.is_empty() {
        return Err(format!("[{name}]: missing {}; a section gives every role", missing.join(", ")));
    }
    let screen = r[CONTENT].1;
    for (key, role, bar) in CORNERS {
        r[role] = match t.get(key) {
            Some(v) => pair(v, &format!("[{name}] {key}"))?,
            None => (r[bar].1, screen),
        };
    }
    Ok(r)
}

/// the light and the dark theme of a file, the default's where it leaves
/// a section out
fn theme(file: &str, text: &str) -> Result<(Roles, Roles), String> {
    let t: toml::Table = text.parse().map_err(|e| format!("{file}: {e}"))?;
    let d: toml::Table = DEFAULT.parse().expect("default.toml");
    for key in t.keys() {
        if key != "light" && key != "dark" {
            return Err(format!("{file}: {key}: not a section; the sections: [light], [dark]"));
        }
    }
    let get = |name: &str| match t.get(name) {
        Some(toml::Value::Table(s)) => section(s, name).map_err(|e| format!("{file}: {e}")),
        Some(_) => Err(format!("{file}: {name}: a section, [{name}]")),
        None => section(d[name].as_table().unwrap(), name),
    };
    Ok((get("light")?, get("dark")?))
}

fn luma(rgb: u32) -> i64 {
    2126 * ((rgb >> 16) & 0xFF) as i64 + 7152 * ((rgb >> 8) & 0xFF) as i64 + 722 * (rgb & 0xFF) as i64
}

/// channel s of rgb888, in linear light with gamma g, 0..1
fn lin(rgb: u32, s: u32, g: f64) -> f64 {
    (((rgb >> s) & 0xFF) as f64 / 255.0).powf(g)
}

/// k thirds of the way from b to f, back to 0..1
fn mix(f: u32, b: u32, k: u32, s: u32) -> f64 {
    let g = if luma(f) >= luma(b) { GAMMA } else { GAMMA_DARK };
    ((lin(f, s, g) * k as f64 + lin(b, s, g) * (3 - k) as f64) / 3.0).powf(1.0 / g)
}

fn q(x: f64, m: f64) -> u32 {
    (x * m + 0.5) as u32
}

/// RGB444 of the colour k thirds of the way from b to f
fn native(f: u32, b: u32, k: u32) -> u32 {
    q(mix(f, b, k, 16), 15.0) << 8 | q(mix(f, b, k, 8), 15.0) << 4 | q(mix(f, b, k, 0), 15.0)
}

/// RGB565 of the colour k thirds of the way from b to f
fn native_565(f: u32, b: u32, k: u32) -> u32 {
    q(mix(f, b, k, 16), 31.0) << 11 | q(mix(f, b, k, 8), 63.0) << 5 | q(mix(f, b, k, 0), 31.0)
}

/// The clut of the roles, a colour per code (0 the background .. 3 the
/// foreground), each rounded by native; the slider: the screen, the track,
/// the track, the marker.
fn clut(r: &Roles, native: fn(u32, u32, u32) -> u32) -> [[u32; 4]; 16] {
    let mut c = [[0u32; 4]; 16];
    for (role, &(f, b)) in r.iter().enumerate() {
        c[role] = if role == SLIDER { [r[CONTENT].1, b, b, f].map(|c| native(c, c, 3)) } else { [0, 1, 2, 3].map(|k| native(f, b, k)) };
    }
    c
}

/// a colour as the panel shows it, rounded to m levels a channel and back
fn rounded(rgb: u32, m: [f64; 3]) -> u32 {
    [16, 8, 0].iter().zip(m).fold(0, |acc, (&s, m)| {
        let v = q(((rgb >> s) & 0xFF) as f64 / 255.0, m) as f64;
        acc | ((v * 255.0 / m + 0.5) as u32) << s
    })
}

/// two colours the same on the panel: in RGB565 and in RGB444
fn same(a: u32, b: u32) -> bool {
    [[31.0, 63.0, 31.0], [15.0; 3]].iter().all(|&m| rounded(a, m) == rounded(b, m))
}

/// APCA 0.0.98G: the lightness contrast Lc of text on bg, signed by polarity
fn apca(text: u32, bg: u32) -> f64 {
    let y = |c: u32| {
        let ch = |s: u32| (((c >> s) & 0xFF) as f64 / 255.0).powf(2.4);
        let y = 0.2126729 * ch(16) + 0.7151522 * ch(8) + 0.0721750 * ch(0);
        if y > 0.022 { y } else { y + (0.022 - y).powf(1.414) }
    };
    let (t, b) = (y(text), y(bg));
    if b > t {
        let s = (b.powf(0.56) - t.powf(0.57)) * 1.14;
        if s < 0.1 { 0.0 } else { (s - 0.027) * 100.0 }
    } else {
        let s = (b.powf(0.65) - t.powf(0.62)) * 1.14;
        if s > -0.1 { 0.0 } else { (s + 0.027) * 100.0 }
    }
}

/// Lc of text on bg, its size, the lowest of RGB888, RGB565 and RGB444
fn lc(text: u32, bg: u32) -> f64 {
    let formats: [fn(u32) -> u32; 3] = [|c| c, |c| rounded(c, [31.0, 63.0, 31.0]), |c| rounded(c, [15.0; 3])];
    formats.iter().map(|f| apca(f(text), f(bg)).abs()).fold(f64::INFINITY, f64::min)
}

/// the warnings of the theme [name]
fn warnings(name: &str, r: &Roles) -> Vec<String> {
    let mut w = Vec::new();
    let mut check = |what: String, text: u32, bg: u32, min: f64| {
        let l = lc(text, bg);
        if l < min {
            w.push(format!("[{name}] {what}: Lc {l:.1}, below {min}"));
        }
    };
    for (key, role) in ROLES {
        let (f, b) = r[role];
        match role {
            SLIDER => check(format!("{key}, the marker on the track"), f, b, 15.0),
            _ => check(format!("{key}, the text on its background"), f, b, 60.0),
        }
    }
    let screen = r[CONTENT].1;
    for (key, role) in [("focus", INVERTED), ("edit", EDIT), ("button", BUTTON)] {
        check(format!("{key}, the bar against the screen"), r[role].1, screen, 15.0);
    }
    check("slider, the track against the screen".into(), r[SLIDER].1, screen, 15.0);
    check("focus against edit".into(), r[INVERTED].1, r[EDIT].1, 30.0);
    // a corner given: its inside joins the bar, its outside the screen
    for (key, role, bar) in CORNERS {
        let (inside, outside) = r[role];
        if !same(inside, r[bar].1) {
            w.push(format!(
                "[{name}] {key}: the inside #{inside:06X} not the bar's #{:06X}: a step where the corner joins the bar",
                r[bar].1
            ));
        }
        if !same(outside, screen) {
            w.push(format!("[{name}] {key}: the outside #{outside:06X} not the screen's #{screen:06X}: a patch around the corner"));
        }
    }
    if r[BACK].1 != screen {
        w.push(format!("[{name}] back: the background not the content's: the corners of the bars on the back row show seams"));
    }
    w
}

fn emit(out: &mut String, name: &str, doc: &str, c: &[[u32; 4]; 16]) {
    out.push_str(&format!("/// {doc}\npub const {name}: Clut = [\n"));
    for e in c {
        out.push_str(&format!("    [0x{:04x}, 0x{:04x}, 0x{:04x}, 0x{:04x}],\n", e[0], e[1], e[2], e[3]));
    }
    out.push_str("];\n");
}

/// the Rust file: a header, the four cluts
fn rust(stem: &str, command: &str, light: &Roles, dark: &Roles) -> String {
    let mut out = format!(
        "// {stem}: generated by minimal-ui-theme, the cluts of a theme for minimal-ui.\n\
         // command: minimal-ui-theme {command}\n\
         // Not to be edited: the colours are in the TOML file.\n"
    );
    emit(&mut out, "LIGHT_444", "The light theme in RGB444.", &clut(light, native));
    emit(&mut out, "DARK_444", "The dark theme in RGB444.", &clut(dark, native));
    emit(&mut out, "LIGHT_565", "The light theme in RGB565.", &clut(light, native_565));
    emit(&mut out, "DARK_565", "The dark theme in RGB565.", &clut(dark, native_565));
    out
}

/// a path by its file name
fn file_name(p: &str) -> &str {
    p.rsplit_once('/').map_or(p, |(_, f)| f)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mut out, mut input) = (None, None);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                return;
            }
            "-o" => {
                i += 1;
                out = Some(args.get(i).cloned().unwrap_or_else(|| die(USAGE)));
            }
            a if a.starts_with('-') || input.is_some() => die(USAGE),
            a => input = Some(a.to_string()),
        }
        i += 1;
    }
    let input = input.unwrap_or_else(|| die(USAGE));
    let text = std::fs::read_to_string(&input).unwrap_or_else(|e| die(&format!("{input}: {e}")));
    let (light, dark) = theme(&input, &text).unwrap_or_else(|e| die(&e));
    for w in warnings("light", &light).iter().chain(&warnings("dark", &dark)) {
        eprintln!("minimal-ui-theme: warning: {input}: {w}");
    }
    let name = file_name(&input);
    let stem = name.strip_suffix(".toml").unwrap_or(name);
    let command: Vec<&str> = args.iter().map(|a| if a.starts_with('-') { a } else { file_name(a) }).collect();
    let rs = rust(stem, &command.join(" "), &light, &dark);
    match out {
        Some(o) => std::fs::write(&o, rs).unwrap_or_else(|e| die(&format!("{o}: {e}"))),
        None => print!("{rs}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROLE_LINES: &str = "status = [\"#212121\", \"#F5F5F5\"]\ntitle = [\"#000000\", \"#F5F5F5\"]\n\
        content = [\"#000000\", \"#F5F5F5\"]\nback = [\"#000000\", \"#F5F5F5\"]\nfocus = [\"#FFFFFF\", \"#0077EE\"]\n\
        edit = [\"#000000\", \"#AACCFF\"]\nbutton = [\"#000000\", \"#CCCCCC\"]\nslider = [\"#000000\", \"#CCCCCC\"]\n";

    #[test]
    fn the_default_without_warnings() {
        let (light, dark) = theme("default.toml", DEFAULT).unwrap();
        assert_eq!(warnings("light", &light), Vec::<String>::new());
        assert_eq!(warnings("dark", &dark), Vec::<String>::new());
    }

    #[test]
    fn a_section_left_out_is_the_default() {
        let (_, dark) = theme("t", &format!("[light]\n{ROLE_LINES}")).unwrap();
        assert_eq!(dark, theme("default.toml", DEFAULT).unwrap().1);
    }

    #[test]
    fn corners_derived_unless_given() {
        let (light, _) = theme("t", &format!("[light]\n{ROLE_LINES}")).unwrap();
        assert_eq!(light[INVERTED_CORNER], (0x0077EE, 0xF5F5F5));
        let (light, _) = theme("t", &format!("[light]\n{ROLE_LINES}focus_corner = [\"#FF0000\", \"#00FF00\"]\n")).unwrap();
        assert_eq!(light[INVERTED_CORNER], (0xFF0000, 0x00FF00));
    }

    #[test]
    fn errors() {
        let missing = ROLE_LINES.replace("edit = [\"#000000\", \"#AACCFF\"]\n", "");
        assert!(theme("t", &format!("[light]\n{missing}")).unwrap_err().contains("missing edit"));
        assert!(
            theme("t", &format!("[light]\n{ROLE_LINES}fokus = [\"#000000\", \"#FFFFFF\"]\n")).unwrap_err().contains("fokus: not a role")
        );
        assert!(theme("t", &format!("[night]\n{ROLE_LINES}")).unwrap_err().contains("night: not a section"));
        assert!(theme("t", &format!("[light]\n{}", ROLE_LINES.replace("#0077EE", "0077EE"))).unwrap_err().contains("not a colour"));
        assert!(theme("t", &format!("[light]\n{}", ROLE_LINES.replace("#0077EE", "#07E"))).unwrap_err().contains("not a colour"));
        assert!(theme("t", "[light\n").unwrap_err().contains("TOML parse error"));
    }

    #[test]
    fn a_warning_below_the_threshold() {
        let low = ROLE_LINES.replace("[\"#000000\", \"#AACCFF\"]", "[\"#000000\", \"#0077EE\"]");
        let (light, _) = theme("t", &format!("[light]\n{low}")).unwrap();
        let w = warnings("light", &light);
        assert!(w.iter().any(|w| w.contains("focus against edit")), "{w:?}");
    }

    #[test]
    fn a_track_the_colour_of_the_screen() {
        let track = ROLE_LINES.replace("slider = [\"#000000\", \"#CCCCCC\"]", "slider = [\"#000000\", \"#F5F5F5\"]");
        let (light, _) = theme("t", &format!("[light]\n{track}")).unwrap();
        let w = warnings("light", &light);
        assert!(w.iter().any(|w| w.contains("the track against the screen")), "{w:?}");
    }

    #[test]
    fn a_corner_that_breaks_the_join() {
        let (light, _) = theme("t", &format!("[light]\n{ROLE_LINES}focus_corner = [\"#FF0000\", \"#00FF00\"]\n")).unwrap();
        let w = warnings("light", &light);
        assert!(w.iter().any(|w| w.contains("focus_corner: the inside #FF0000 not the bar's #0077EE")), "{w:?}");
        assert!(w.iter().any(|w| w.contains("focus_corner: the outside #00FF00 not the screen's #F5F5F5")), "{w:?}");
        // a difference the panel does not show: no warning
        let (light, _) = theme("t", &format!("[light]\n{ROLE_LINES}focus_corner = [\"#0077EF\", \"#F5F5F5\"]\n")).unwrap();
        assert!(!warnings("light", &light).iter().any(|w| w.contains("focus_corner")));
    }
}

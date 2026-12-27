// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! minimal-ui-theme: the cluts of a theme for minimal-ui, from a TOML file
//! to a Rust file. Run by hand, not in the build: the application includes
//! the Rust file in its sources, a module, and names its type in `App`,
//! `type Theme = theme::Theme;`; minimal-ui includes its own,
//! `minimal-ui/themes/default.rs`, as `DefaultTheme` (DESIGN.md, Colours).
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
//! Inks, for the pictures of an application at 8 bpp, optional: `[light.inks]`
//! and `[dark.inks]`, `name = "#RRGGBB"`, the same names in both, at most 64,
//! numbered in the order of `[light.inks]`. Each ink three entries, the
//! colour full, two thirds and a third, blended over the content background
//! as the roles' blends (LIGHT_INKS_444, ...); a constant per name, its
//! number, in the module `inks` (`trace` the constant `TRACE`).
//!
//! An error (the TOML, a role missing or unknown, a colour, the inks): no
//! file, exit code 1.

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

/// the inks of a theme: the name, the colour RGB888, in the order of the file
type Inks = Vec<(String, u32)>;

/// the most inks: 64 + 3 x 64 entries of a CLUT of 256
const MAX_INKS: usize = 64;

/// a section of a theme: its roles, its inks
type Section = (Roles, Inks);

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

/// the inks of [name.inks]: names of lower-case letters, digits and _, a
/// letter first; colours
fn inks(v: &toml::Value, name: &str) -> Result<Inks, String> {
    let t = v.as_table().ok_or_else(|| format!("[{name}] inks: a table, [{name}.inks]"))?;
    if t.len() > MAX_INKS {
        return Err(format!("[{name}.inks]: {} inks, at most {MAX_INKS}", t.len()));
    }
    let mut out = Vec::new();
    for (key, v) in t {
        let ok = key.starts_with(|c: char| c.is_ascii_lowercase())
            && key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if !ok {
            return Err(format!("[{name}.inks] {key}: a name of lower-case letters, digits and _, a letter first"));
        }
        out.push((key.clone(), colour(v, &format!("[{name}.inks] {key}"))?));
    }
    Ok(out)
}

/// the roles of the section [name]: every role given, the corners derived
/// unless given; its inks
fn section(t: &toml::Table, name: &str) -> Result<Section, String> {
    for key in t.keys() {
        if key != "inks" && !ROLES.iter().any(|r| r.0 == key) && !CORNERS.iter().any(|c| c.0 == key) {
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
    let k = match t.get("inks") {
        Some(v) => inks(v, name)?,
        None => Vec::new(),
    };
    Ok((r, k))
}

/// the light and the dark theme of a file, the default's where it leaves
/// a section out; the inks of each, the dark's in the order of the light's
fn theme(file: &str, text: &str) -> Result<(Section, Section), String> {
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
    let ((light, li), (dark, di)) = (get("light")?, get("dark")?);
    // the same names: the dark's in the light's order
    let mut dk = Vec::new();
    for (n, _) in &li {
        match di.iter().find(|d| &d.0 == n) {
            Some(d) => dk.push(d.clone()),
            None => return Err(format!("{file}: [dark.inks]: {n} missing; the same inks as [light.inks]")),
        }
    }
    if let Some(d) = di.iter().find(|d| !li.iter().any(|l| l.0 == d.0)) {
        return Err(format!("{file}: [light.inks]: {} missing; the same inks as [dark.inks]", d.0));
    }
    Ok(((light, li), (dark, dk)))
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

/// The entries of the inks: each ink full, two thirds, a third, over the
/// content background, each rounded by native.
fn ink_entries(r: &Roles, k: &Inks, native: fn(u32, u32, u32) -> u32) -> Vec<u32> {
    k.iter().flat_map(|&(_, c)| [3, 2, 1].map(|t| native(c, r[CONTENT].1, t))).collect()
}

fn emit_inks(out: &mut String, name: &str, doc: &str, e: &[u32]) {
    out.push_str(&format!("/// {doc}\npub const {name}: [u16; {}] = [", e.len()));
    for (i, c) in e.iter().enumerate() {
        out.push_str(if i % 3 == 0 { "\n    " } else { " " });
        out.push_str(&format!("0x{c:04x},"));
    }
    out.push_str(if e.is_empty() { "];\n" } else { "\n];\n" });
}

/// the Rust file: a header, the four cluts, the inks, the twelve cluts
/// placed (place!), the theme's type
fn rust(stem: &str, command: &str, (light, li): &Section, (dark, di): &Section) -> String {
    let mut out = format!(
        "// {stem}: generated by minimal-ui-theme, the cluts of a theme for minimal-ui.\n\
         // command: minimal-ui-theme {command}\n\
         // Not to be edited: the colours are in the TOML file. A module of the\n\
         // application, its type named in App: `type Theme = theme::Theme;`.\n\
         use minimal_ui::Clut;\n"
    );
    emit(&mut out, "LIGHT_444", "The light theme in RGB444.", &clut(light, native));
    emit(&mut out, "DARK_444", "The dark theme in RGB444.", &clut(dark, native));
    emit(&mut out, "LIGHT_565", "The light theme in RGB565.", &clut(light, native_565));
    emit(&mut out, "DARK_565", "The dark theme in RGB565.", &clut(dark, native_565));
    emit_inks(&mut out, "LIGHT_INKS_444", "The inks of the light theme in RGB444: each full, 2/3, 1/3.", &ink_entries(light, li, native));
    emit_inks(&mut out, "DARK_INKS_444", "The inks of the dark theme in RGB444.", &ink_entries(dark, di, native));
    emit_inks(&mut out, "LIGHT_INKS_565", "The inks of the light theme in RGB565.", &ink_entries(light, li, native_565));
    emit_inks(&mut out, "DARK_INKS_565", "The inks of the dark theme in RGB565.", &ink_entries(dark, di, native_565));
    let n8 = 64 + 3 * li.len();
    // the alignment of the CLUT of 8 bpp: its size in bytes rounded up (place!)
    let a8 = match 2 * n8 {
        n if n > 256 => 512,
        n if n > 128 => 256,
        _ => 128,
    };
    let fc = [("444", "LIGHT"), ("444", "DARK"), ("565", "LIGHT"), ("565", "DARK")];
    for (f, c) in fc {
        out.push_str(&format!("minimal_ui::place!(PLACED_{c}_{f}, {c}_{f});\n"));
    }
    for (f, c) in fc {
        out.push_str(&format!("minimal_ui::place!(PLACED_{c}_4BPP_{f}, 64, [u16; 16], minimal_ui::clut::clut_4(&{c}_{f}));\n"));
    }
    for (f, c) in fc {
        out.push_str(&format!(
            "minimal_ui::place!(PLACED_{c}_8BPP_{f}, {a8}, [u16; {n8}], minimal_ui::clut::clut_8_with::<{n8}>(&{c}_{f}, &{c}_INKS_{f}));\n"
        ));
    }
    out.push_str("/// The theme, for `App`: its cluts at 2, 4 and 8 bpp.\npub struct Theme;\n\nimpl minimal_ui::Theme for Theme {\n");
    for (f, c) in fc {
        out.push_str(&format!("    const {c}_{f}: &'static Clut = &PLACED_{c}_{f}.0;\n"));
    }
    for (f, c) in fc {
        out.push_str(&format!("    const {c}_4BPP_{f}: &'static [u16; 16] = &PLACED_{c}_4BPP_{f}.0;\n"));
    }
    for (f, c) in fc {
        out.push_str(&format!("    const {c}_8BPP_{f}: &'static [u16] = &PLACED_{c}_8BPP_{f}.0;\n"));
    }
    out.push_str("}\n");
    out.push_str("/// The inks by name: the number of each (minimal_ui::ink()).\npub mod inks {");
    for (i, (n, _)) in li.iter().enumerate() {
        out.push_str(&format!("\n    pub const {}: u8 = {i};", n.to_uppercase()));
    }
    out.push_str(if li.is_empty() { "}\n" } else { "\n}\n" });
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
    for w in warnings("light", &light.0).iter().chain(&warnings("dark", &dark.0)) {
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
        let ((light, _), (dark, _)) = theme("default.toml", DEFAULT).unwrap();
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
        let ((light, _), _) = theme("t", &format!("[light]\n{ROLE_LINES}")).unwrap();
        assert_eq!(light[INVERTED_CORNER], (0x0077EE, 0xF5F5F5));
        let ((light, _), _) = theme("t", &format!("[light]\n{ROLE_LINES}focus_corner = [\"#FF0000\", \"#00FF00\"]\n")).unwrap();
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
        let ((light, _), _) = theme("t", &format!("[light]\n{low}")).unwrap();
        let w = warnings("light", &light);
        assert!(w.iter().any(|w| w.contains("focus against edit")), "{w:?}");
    }

    #[test]
    fn a_track_the_colour_of_the_screen() {
        let track = ROLE_LINES.replace("slider = [\"#000000\", \"#CCCCCC\"]", "slider = [\"#000000\", \"#F5F5F5\"]");
        let ((light, _), _) = theme("t", &format!("[light]\n{track}")).unwrap();
        let w = warnings("light", &light);
        assert!(w.iter().any(|w| w.contains("the track against the screen")), "{w:?}");
    }

    #[test]
    fn inks_in_the_order_of_the_file() {
        let inks = "[light.inks]\ntrace = \"#D02020\"\nmarker = \"#208020\"\n";
        let dark = "[dark.inks]\nmarker = \"#60D060\"\ntrace = \"#FF6060\"\n";
        let text = format!("[light]\n{ROLE_LINES}{inks}[dark]\n{ROLE_LINES}{dark}");
        let ((light, li), (_, di)) = theme("t", &text).unwrap();
        assert_eq!(li, vec![("trace".to_string(), 0xD02020), ("marker".to_string(), 0x208020)]);
        // the dark's in the light's order
        assert_eq!(di, vec![("trace".to_string(), 0xFF6060), ("marker".to_string(), 0x60D060)]);
        // full, 2/3, 1/3 over the content background
        let e = ink_entries(&light, &li, native);
        assert_eq!(e.len(), 6);
        assert_eq!(e[0], native(0xD02020, 0xF5F5F5, 3));
        assert_eq!(e[1], native(0xD02020, 0xF5F5F5, 2));
        assert_eq!(e[2], native(0xD02020, 0xF5F5F5, 1));
        let rs = rust("t", "t.toml", &theme("t", &text).unwrap().0, &theme("t", &text).unwrap().1);
        assert!(rs.contains("pub const TRACE: u8 = 0;") && rs.contains("pub const MARKER: u8 = 1;"), "{rs}");
        assert!(rs.contains("pub const LIGHT_INKS_565: [u16; 6]"));
    }

    #[test]
    fn no_inks() {
        let rs = rust("d", "d.toml", &theme("d", DEFAULT).unwrap().0, &theme("d", DEFAULT).unwrap().1);
        assert!(rs.contains("pub const LIGHT_INKS_444: [u16; 0] = [];"), "{rs}");
        assert!(rs.contains("pub mod inks {}"));
    }

    #[test]
    fn errors_of_the_inks() {
        let l = |inks: &str| format!("[light]\n{ROLE_LINES}[light.inks]\n{inks}[dark]\n{ROLE_LINES}[dark.inks]\ntrace = \"#FF6060\"\n");
        assert!(theme("t", &l("trace = \"#D02020\"\nmarker = \"#208020\"\n")).unwrap_err().contains("marker missing"));
        assert!(theme("t", &l("")).unwrap_err().contains("[light.inks]: trace missing"));
        assert!(theme("t", &l("Trace = \"#D02020\"\n")).unwrap_err().contains("a name of lower-case letters"));
        assert!(theme("t", &l("trace = \"red\"\n")).unwrap_err().contains("not a colour"));
        let many: String = (0..65).map(|i| format!("i{i} = \"#000000\"\n")).collect();
        assert!(theme("t", &l(&many)).unwrap_err().contains("at most 64"));
    }

    #[test]
    fn a_corner_that_breaks_the_join() {
        let ((light, _), _) = theme("t", &format!("[light]\n{ROLE_LINES}focus_corner = [\"#FF0000\", \"#00FF00\"]\n")).unwrap();
        let w = warnings("light", &light);
        assert!(w.iter().any(|w| w.contains("focus_corner: the inside #FF0000 not the bar's #0077EE")), "{w:?}");
        assert!(w.iter().any(|w| w.contains("focus_corner: the outside #00FF00 not the screen's #F5F5F5")), "{w:?}");
        // a difference the panel does not show: no warning
        let ((light, _), _) = theme("t", &format!("[light]\n{ROLE_LINES}focus_corner = [\"#0077EF\", \"#F5F5F5\"]\n")).unwrap();
        assert!(!warnings("light", &light).iter().any(|w| w.contains("focus_corner")));
    }
}

// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The characters of a font: code point ranges (-m of fontconv.py), the
//! characters of a text file, and the string literals of a Rust source
//! file (the forms), for the build step.

use std::collections::BTreeSet;

/// '32-126,0x3000-0x303f,$ff01': a set of code points.
pub fn ranges(spec: &str) -> Result<BTreeSet<u32>, String> {
    let mut out = BTreeSet::new();
    for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (lo, hi) = match part.split_once('-') {
            Some((a, b)) => (num(a)?, num(b)?),
            None => (num(part)?, num(part)?),
        };
        out.extend(lo..=hi);
    }
    Ok(out)
}

fn num(s: &str) -> Result<u32, String> {
    let s = s.trim();
    let r = if let Some(h) = s.strip_prefix('$') {
        u32::from_str_radix(h, 16)
    } else if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u32::from_str_radix(h, 16)
    } else {
        s.parse()
    };
    r.map_err(|_| format!("not a number: {s}"))
}

/// The characters of a text: line ends and other control characters are
/// ignored, as fontconv.py does.
pub fn of_text(text: &str) -> BTreeSet<u32> {
    text.chars().map(|c| c as u32).filter(|&c| c >= 0x20 && c != 0x7F).collect()
}

/// The text of the string literals of Rust source: "..." with the escapes
/// \n \r \t \\ \0 \' \" \xNN \u{...} and line continuations; raw strings
/// r"..." r#"..."#. Comments and character literals are skipped.
pub fn string_literals(src: &str) -> Result<String, String> {
    let s: Vec<char> = src.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if c == '/' && s.get(i + 1) == Some(&'/') {
            while i < s.len() && s[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && s.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < s.len() && !(s[i] == '*' && s[i + 1] == '/') {
                i += 1;
            }
            i += 2;
        } else if c == 'r' && (s.get(i + 1) == Some(&'"') || s.get(i + 1) == Some(&'#')) && !ident(&s, i) {
            let mut j = i + 1;
            let mut hashes = 0;
            while s.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            if s.get(j) != Some(&'"') {
                i += 1;
                continue;
            }
            j += 1;
            loop {
                if j >= s.len() {
                    return Err("raw string without end".into());
                }
                if s[j] == '"' && (0..hashes).all(|k| s.get(j + 1 + k) == Some(&'#')) {
                    break;
                }
                out.push(s[j]);
                j += 1;
            }
            out.push('\n');
            i = j + 1 + hashes;
        } else if c == '\'' {
            // a character literal, or a lifetime
            if s.get(i + 1) == Some(&'\\') {
                let mut j = i + 2;
                while j < s.len() && s[j] != '\'' {
                    j += 1;
                }
                i = j + 1;
            } else if s.get(i + 2) == Some(&'\'') {
                i += 3;
            } else {
                i += 1;
            }
        } else if c == '"' {
            let mut j = i + 1;
            loop {
                match s.get(j) {
                    None => return Err("string without end".into()),
                    Some('"') => break,
                    Some('\\') => {
                        let (ch, n) = escape(&s, j)?;
                        if let Some(ch) = ch {
                            out.push(ch);
                        }
                        j += n;
                    }
                    Some(&ch) => {
                        out.push(ch);
                        j += 1;
                    }
                }
            }
            out.push('\n');
            i = j + 1;
        } else {
            i += 1;
        }
    }
    Ok(out)
}

/// r is part of an identifier (br"", or a name ending in r)
fn ident(s: &[char], i: usize) -> bool {
    i > 0 && (s[i - 1].is_alphanumeric() || s[i - 1] == '_')
}

/// An escape at s[j] == '\\': the character (None for a line continuation)
/// and its length.
fn escape(s: &[char], j: usize) -> Result<(Option<char>, usize), String> {
    let e = *s.get(j + 1).ok_or("escape at the end")?;
    Ok(match e {
        'n' => (Some('\n'), 2),
        'r' => (Some('\r'), 2),
        't' => (Some('\t'), 2),
        '\\' => (Some('\\'), 2),
        '0' => (Some('\0'), 2),
        '\'' => (Some('\''), 2),
        '"' => (Some('"'), 2),
        'x' => {
            let h: String = s[j + 2..j + 4].iter().collect();
            let v = u32::from_str_radix(&h, 16).map_err(|_| format!("\\x{h}"))?;
            (char::from_u32(v), 4)
        }
        'u' => {
            let end = (j..s.len()).find(|&k| s[k] == '}').ok_or("\\u without }")?;
            let h: String = s[j + 3..end].iter().filter(|&&c| c != '_').collect();
            let v = u32::from_str_radix(&h, 16).map_err(|_| format!("\\u{{{h}}}"))?;
            (Some(char::from_u32(v).ok_or(format!("\\u{{{h}}}"))?), end + 1 - j)
        }
        '\n' => {
            let mut k = j + 2;
            while k < s.len() && s[k].is_whitespace() {
                k += 1;
            }
            (None, k - j)
        }
        _ => return Err(format!("unknown escape \\{e}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_as_fontconv() {
        let r = ranges("32-34,0x41,$42").unwrap();
        assert_eq!(r.into_iter().collect::<Vec<_>>(), vec![32, 33, 34, 0x41, 0x42]);
    }

    #[test]
    fn literals() {
        let src = r##"
            // "not this"
            const A: &str = "Settings 设置";
            /* "nor this" */
            const B: &str = "\u{ebdc}\u{f09c} \x41\n";
            const C: char = '"';
            const D: &str = r#"raw "x""#;
            fn f<'a>(x: &'a str) {}
        "##;
        let t = string_literals(src).unwrap();
        assert!(t.contains("Settings 设置"));
        assert!(t.contains("\u{ebdc}\u{f09c} A"));
        assert!(t.contains("raw \"x\""));
        assert!(!t.contains("not this"));
        assert!(!t.contains("nor this"));
    }
}

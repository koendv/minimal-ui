// SPDX-License-Identifier: MIT-0
// Copyright (c) 2026 Koen De Vleeschauwer

//! The source fonts: pinned by URL and SHA-256, downloaded once into a
//! cache, so the fonts and their glyphs are the same in every build.
//!
//! A font is found:
//!   1. at the path in the environment variable of the font
//!      (`MINIMAL_UI_FONT_NOTO`, `MINIMAL_UI_FONT_ICONS`): a local file, no
//!      check of its hash; for a build without network or a font of your
//!      own;
//!   2. in the cache, `$XDG_CACHE_HOME/minimal-ui/` or
//!      `~/.cache/minimal-ui/`, the file named after its hash;
//!   3. downloaded into the cache, its SHA-256 checked.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// A source font, pinned.
pub struct Pinned {
    /// the name in the environment variable: MINIMAL_UI_FONT_{env}
    pub env: &'static str,
    pub file: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub about: &'static str,
}

/// Noto Sans CJK SC Regular, version 2.004: the official OTF of the release
/// Sans2.004 of notofonts/noto-cjk. The same glyphs, bit for bit, as the
/// subset mui_2bpp keeps (checked: the fonts of its demo, the same bytes).
pub const NOTO_SANS_CJK_SC: Pinned = Pinned {
    env: "NOTO",
    file: "NotoSansCJKsc-Regular.otf",
    url: "https://github.com/notofonts/noto-cjk/raw/523d033d6cb47f4a80c58a35753646f5c3608a78/Sans/OTF/SimplifiedChinese/NotoSansCJKsc-Regular.otf",
    sha256: "2c76254f6fc379fddfce0a7e84fb5385bb135d3e399294f6eeb6680d0365b74b",
    about: "Noto Sans CJK SC Regular 2.004, SIL Open Font License 1.1",
};

/// Material Symbols Outlined 2.978, the variable font of
/// google/material-design-icons, commit 10ecc14790 (2026-10-23). The crate
/// uses one instance, AXES: outline, the smallest optical size, as
/// mui_2bpp. FreeType sets the axes; fontTools' instancer, with which
/// mui_2bpp made its static instance, rounds the outline to whole units, so
/// a few pixels of a glyph differ from mui_2bpp's fonts.
pub const MATERIAL_SYMBOLS: Pinned = Pinned {
    env: "ICONS",
    file: "MaterialSymbolsOutlined[FILL,GRAD,opsz,wght].ttf",
    url: "https://github.com/google/material-design-icons/raw/10ecc14790612ca8fd164e3f4ffe9c16fc50d5b7/variablefont/MaterialSymbolsOutlined%5BFILL,GRAD,opsz,wght%5D.ttf",
    sha256: "f7837ba8573d9a7a74931618ced8307bc81f96d49af296bf6c8052c772ed5282",
    about: "Material Symbols Outlined 2.978, Apache License 2.0",
};

/// The instance of Material Symbols: outline (FILL 0), grade 0, optical
/// size 20, weight 400.
pub const MATERIAL_AXES: [(&str, f64); 4] = material_axes(20.0);

/// The instance of Material Symbols at an optical size: 20 or 24, the sizes
/// drawn on the pixel grid, as the icons are drawn.
pub const fn material_axes(opsz: f64) -> [(&'static str, f64); 4] {
    [("FILL", 0.0), ("GRAD", 0.0), ("opsz", opsz), ("wght", 400.0)]
}

/// The path of a pinned font: the environment, the cache, or downloaded.
pub fn path(p: &Pinned) -> Result<PathBuf, String> {
    let var = format!("MINIMAL_UI_FONT_{}", p.env);
    if let Ok(local) = std::env::var(&var) {
        let local = PathBuf::from(local);
        if !local.is_file() {
            return Err(format!("{var}={}: no such file", local.display()));
        }
        return Ok(local);
    }
    let dir = cache_dir().ok_or("no cache directory: set XDG_CACHE_HOME or HOME")?;
    let cached = dir.join(format!("{}-{}", &p.sha256[..16], p.file));
    if cached.is_file() && sha256_of(&cached)? == p.sha256 {
        return Ok(cached);
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    eprintln!("minimal-ui-fonts: downloading {} ({})", p.file, p.about);
    let bytes = download(p.url)?;
    let got = hex(&Sha256::digest(&bytes));
    if got != p.sha256 {
        return Err(format!("{}: SHA-256 {got}, pinned {}; the file at the URL changed. Set {var} to a local copy.", p.url, p.sha256));
    }
    let tmp = cached.with_extension("part");
    std::fs::write(&tmp, &bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &cached).map_err(|e| format!("{}: {e}", cached.display()))?;
    Ok(cached)
}

fn cache_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
    Some(base.join("minimal-ui"))
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    let mut resp = ureq::get(url).call().map_err(|e| format!("{url}: {e}"))?;
    resp.body_mut().with_config().limit(64 << 20).read_to_vec().map_err(|e| format!("{url}: {e}"))
}

pub fn sha256_of(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(hex(&Sha256::digest(&bytes)))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|v| format!("{v:02x}")).collect()
}

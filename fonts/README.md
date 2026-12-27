# fonts

The source fonts are not kept here. minimal-ui-fonts renders them, on the PC at build time, into the 2 bpp bitmap fonts the crate reads; the program on the MCU holds only those bitmaps, slimmed to the characters of the forms.

| font | | where from | license |
|---|---|---|---|
| Noto Sans CJK SC Regular 2.004 | text, English and Chinese | downloaded once, pinned (URL and SHA-256 in `tools/minimal-ui-fonts/src/fetch.rs`), cached in `~/.cache/minimal-ui/` | SIL Open Font License 1.1, `OFL.txt` |
| Material Symbols Outlined 2.978 | the controls, the icons | downloaded once, pinned, cached, as Noto: the variable font | Apache License 2.0, `LICENSE-MaterialSymbols.txt` |
| `MaterialSymbolsOutlined.codepoints` | icon names and code points | from the same release | Apache License 2.0 |

If the build cannot download the fonts from GitHub, run `sh fonts/download.sh`.

## Noto Sans CJK SC

The official `NotoSansCJKsc-Regular.otf` of the release Sans2.004 of notofonts/noto-cjk (commit 523d033d6c). Noto Sans CJK has its own Latin, Greek and Cyrillic, drawn to go with the ideographs: one font for English and Chinese, one baseline. The SC face matters: many ideographs differ between the regions, e.g. 骨 直 角 文 置 in SC and JP.

mui_2bpp keeps a subset of the SC face of Debian's `NotoSansCJK-Regular.ttc`, the same version. FreeType draws the same glyphs from both: the fonts of the mui_2bpp demo, made by minimal-ui-fonts from the official file, are the same bytes as mui_2bpp's.

A local copy instead of the download: `MINIMAL_UI_FONT_NOTO=path`.

## Material Symbols

Material Symbols Outlined, version 2.978, from google/material-design-icons, `variablefont/`, commit 10ecc14790: a variable font with the axes FILL, GRAD, opsz and wght. The crate uses one instance, outline (FILL 0), weight 400, grade 0, at one of the two optical sizes drawn on the pixel grid, as the status row is high (`Icons` of the build step): opsz 24 at 24 pixels for a status row of 24 (the default, `Icons::Px24`); opsz 20 at 20 pixels for a status row of 16 pixels, as mui_2bpp (`Icons::Px20`, the demo menu, the reference of the tests). Outline, not filled: with FILL 1 the icons of an empty state are filled as well.

FreeType sets the axes of the variable font. mui_2bpp made a static instance with fontTools' instancer, which rounds the outline to whole font units; FreeType keeps the fractions. So a few pixels of a glyph differ from mui_2bpp's fonts: 3 to 10 of 180 to 580 in the icons and controls of its demo. The references of the tests are drawn by mui_2bpp with the fonts of minimal-ui-fonts (`tests/ref/`).

The controls font of the crate (`minimal-ui/src/fonts/controls_28.rs`, checkbox and radio button at 28 pixels) is made from this instance.

A local copy instead of the download: `MINIMAL_UI_FONT_ICONS=path`; a static font is taken as it is, without axes.

## License of the generated fonts

The comment at the top of each generated font names the font and its license. Under the SIL Open Font License the bitmaps are a Modified Version of the font and stay under that license; the icons stay under the Apache License 2.0.

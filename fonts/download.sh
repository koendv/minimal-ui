#!/bin/sh
# SPDX-License-Identifier: MIT-0
# Copyright (c) 2026 Koen De Vleeschauwer
#
# Download the two source fonts of minimal-ui by hand, from jsDelivr.
#
# When: only if the build cannot download the fonts from GitHub.
# How: run this script once, then build as usual:
#
#     sh fonts/download.sh
#
# If jsDelivr does not work either, download the fonts elsewhere and set
# MINIMAL_UI_FONT_NOTO and MINIMAL_UI_FONT_ICONS to the paths of the files.
# Tsinghua University, China, has copies:
# - Noto Sans CJK 2.004:
#   https://mirrors.tuna.tsinghua.edu.cn/github-release/googlefonts/noto-cjk/
# - Material Symbols, in the package ttf-material-symbols-variable, perhaps
#   another version:
#   https://mirrors.tuna.tsinghua.edu.cn/archlinux/extra/os/x86_64/
#
# The file names and addresses follow tools/minimal-ui-fonts/src/fetch.rs.
# The build checks the SHA-256 of the files.
set -e
dir="${XDG_CACHE_HOME:-$HOME/.cache}/minimal-ui"
mkdir -p "$dir"

curl -fL -o "$dir/2c76254f6fc379fd-NotoSansCJKsc-Regular.otf" \
    'https://cdn.jsdelivr.net/gh/notofonts/noto-cjk@523d033d6cb47f4a80c58a35753646f5c3608a78/Sans/OTF/SimplifiedChinese/NotoSansCJKsc-Regular.otf'

curl -fL -o "$dir/f7837ba8573d9a7a-MaterialSymbolsOutlined[FILL,GRAD,opsz,wght].ttf" \
    'https://cdn.jsdelivr.net/gh/google/material-design-icons@10ecc14790612ca8fd164e3f4ffe9c16fc50d5b7/variablefont/MaterialSymbolsOutlined%5BFILL,GRAD,opsz,wght%5D.ttf'

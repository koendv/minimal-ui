#!/bin/sh
# SPDX-License-Identifier: MIT-0
# Copyright (c) 2026 Koen De Vleeschauwer
#
# The GIF of the oscilloscope in OVERVIEW.md: the example at 8 bpp, the
# focus on Run, stopped; running at 1V, 32 frames of 40 ms; while running
# V/div to 2V and 5V, 600 ms each; running at 5V, 32 frames; stopped
# again. The frames named NNN-MS.pnm for
# tools/arm-can-tool-gif/gif.py, which makes the GIF. Needs Pillow. With
# round: the round layout (the example's feature round), 240 x 240, all
# outside the circle transparent.
#
#     sh gif.sh ../../docs/oscilloscope.gif
#     sh gif.sh ../../docs/oscilloscope-round.gif round
set -e
out=$(realpath -m "$1")
here=$(dirname "$(realpath "$0")")
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
frames="$(printf 'fi%.0s' $(seq 32))"
keys="nni s$frames pi ui ui ni $frames si"
cd "$here/../../tests/oscilloscope"
if [ "$2" = round ]; then features="--features round"; radius=120; else features=""; radius=45; fi
MINIMAL_UI_PNM="$tmp/raw" cargo run -q $features --example oscilloscope -- "$keys" > /dev/null
mkdir "$tmp/frames"
n=0
last=$(ls "$tmp/raw" | wc -l)
for f in "$tmp"/raw/scope-*.pnm; do
    n=$((n + 1))
    # the start and the end 1500 ms; p, u, u, n, frames 34 to 37, after the 32
    # frames 600 ms; the frames 40 ms
    if [ $n -eq 1 ] || [ $n -eq "$last" ]; then ms=1500; elif [ $n -ge 34 ] && [ $n -le 37 ]; then ms=600; else ms=40; fi
    cp "$f" "$tmp/frames/$(printf '%03d' $n)-$ms.pnm"
done
python3 "$here/../arm-can-tool-gif/gif.py" "$tmp/frames" "$out" $radius

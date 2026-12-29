#!/bin/sh
# build/gorv32-ram-fault.zip: this directory, to attach to an issue: the
# sources, the bitstreams, timing reports, test programs and results. Not the
# netlists generated from Gowin's IP: ip/gen.sh makes them. The zip is refused
# if a text in it has the user's name, home directory or a netlist of the IP.
set -e
cd "$(dirname "$0")"
Z=gorv32-ram-fault
rm -rf build; mkdir -p build/$Z
D="bareext bareext12 bare32 bare64 baremin cpuless"
set -- README.md gowin.sh make_zip.sh ip/gen.sh ip/gowin_gorv32.prj.in ip/*/gorv32_config.vh ip/*/*.ipc \
  designs/build.sh prog/*.c prog/*.S prog/*.ld prog/*.sh prog/*.py prog/*.cfg prog/*.elf prog/results/*
for d in $D; do
  set -- "$@" $(ls designs/$d/*.v designs/$d/*.cst designs/$d/*.sdc designs/$d/*.tcl) \
    designs/$d/impl/pnr/$d.fs designs/$d/impl/pnr/$d.tr designs/$d/impl/pnr/$d.rpt.txt
done
for f; do
  [ -s "$f" ] || { echo "missing: $f"; exit 1; }
  mkdir -p "build/$Z/$(dirname "$f")"; cp -p "$f" "build/$Z/$f"
done
# Gowin's tools write the full path of the project in their reports
find build/$Z -name '*.tr' -o -name '*.txt' -o -name '*.fs' -o -name '*.log' | xargs sed -i "s#$PWD/##g"
if find build/$Z -name 'gowin_gorv32.v*' | grep . ||
   grep -rlaiE "$HOME|$(id -un)|pragma protect" build/$Z --exclude=make_zip.sh; then
  echo "refused: see the files above"; exit 1
fi
(cd build && zip -qr9 $Z.zip $Z)
ls -l build/$Z.zip

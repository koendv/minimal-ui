#!/bin/sh
# Generate the netlists of the GoRV32, ip/*/gowin_gorv32.v, with GowinSynthesis
# from the IP's own sources, as the IP Core Generator does. The configurations
# in parallel. GOWIN: the install directory of the Gowin EDA (../gowin.sh).
#   gen.sh [gorv32_32k gorv32_64k gorv32_min]
cd "$(dirname "$0")" || exit 1
. ../gowin.sh
[ $# -gt 0 ] || set -- gorv32_32k gorv32_64k gorv32_min
gen() {
  dir=$PWD/$1
  mkdir -p "$1/build" && cd "$1/build" || exit 1
  rm -f gowin_gorv32.vg
  sed -e "s#@GOWIN@#$GOWIN#g" -e "s#@DIR@#$dir#g" ../../gowin_gorv32.prj.in > gowin_gorv32.prj
  gowin GowinSynthesis -prj gowin_gorv32.prj > gen.log 2>&1
  [ -s gowin_gorv32.vg ] || { echo "$1: failed, see ip/$1/build/gen.log"; exit 1; }
  cp gowin_gorv32.vg ../gowin_gorv32.v && echo "$1: ok"
}
pids=
for c; do gen "$c" & pids="$pids $!"; done
rc=0; for p in $pids; do wait "$p" || rc=1; done
exit $rc

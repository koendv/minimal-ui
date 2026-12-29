#!/bin/sh
# Build the bitstreams, in parallel: designs/*/impl/pnr/*.fs. First ip/gen.sh.
#   build.sh [bareext bareext12 bare32 bare64 baremin cpuless]
cd "$(dirname "$0")" || exit 1
. ../gowin.sh
[ $# -gt 0 ] || set -- bareext bareext12 bare32 bare64 baremin cpuless
build() {
  cd "$1" || exit 1
  rm -f "impl/pnr/$1.fs"
  gowin gw_sh build.tcl > build.log 2>&1
  [ -s "impl/pnr/$1.fs" ] || { echo "$1: failed, see designs/$1/build.log"; exit 1; }
  echo "$1: ok"
}
pids=
for d; do build "$d" & pids="$pids $!"; done
rc=0; for p in $pids; do wait "$p" || rc=1; done
exit $rc

#!/bin/sh
# Every design loaded into the FPGA's SRAM and tested, the results in
# prog/results/, about 6 minutes. RUNS: runs of a test, default 5.
# run_all.sh [bareext bareext12 bare32 baremin bare64 cpuless]
# PORT: the UART of the board, for the test without a CPU.
cd "$(dirname "$0")/.." || exit 1
RUNS=${RUNS:-5}; PORT=${PORT:-/dev/ttyUSB1}
R=prog/results; mkdir -p $R
load() { openFPGALoader -b tangnano20k designs/$1/impl/pnr/$1.fs > /dev/null 2>&1 || { echo "$1: not loaded"; exit 1; }; sleep 1; }
run() { SECONDS_RUN=$1 sh prog/run.sh prog/$2.elf $R/$3 "$4" || exit 1; }
[ $# -gt 0 ] || set -- bareext bareext12 bare32 baremin bare64 cpuless
for d; do
  load $d
  [ $d = cpuless ] || run 8 sweep-onchip $d-sweep 2
  case $d in
  bareext)
    run 5 sweep-ext       bareext-sweep-ext 2
    run 2 btest-ext       bareext-ext    "$RUNS"
    run 2 btest-32k-upper bareext-onchip "$RUNS"
    run 1 speed-ext       speed-ext    1
    run 1 speed-onchip    speed-onchip 1 ;;
  bareext12)
    run 4 btest-ext       bareext12-ext    2
    run 4 btest-32k-upper bareext12-onchip "$RUNS" ;;
  bare32|baremin)
    run 2 btest-32k-upper $d-upper "$RUNS"
    run 2 btest-32k-lower $d-lower "$RUNS" ;;
  bare64)
    run 4 btest-64k-upper $d-upper "$RUNS"
    run 4 btest-64k-lower $d-lower "$RUNS" ;;
  cpuless)
    # whole lines of 18 fields; the second field: the errors of the round
    stty -F "$PORT" 115200 raw -echo || exit 1
    timeout 20 cat "$PORT" | tr -d '\r' | awk 'NF == 18 && length($0) == 97' > $R/cpuless.txt
    [ -s $R/cpuless.txt ] || { echo "cpuless: nothing received on $PORT"; rm -f $R/cpuless.txt; exit 1; }
    awk '{ n++; if ($2 != "00000000") bad++ } END { print "cpuless: " n " rounds, " bad + 0 " with errors" }' $R/cpuless.txt ;;
  esac
done

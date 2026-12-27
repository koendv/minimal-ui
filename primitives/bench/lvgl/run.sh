#!/bin/sh
# run.sh [OPT [BENCH]]: LVGL 9's rounded box (rbox.c, the default) or line (line.c) on the Nucleo-G0B1RE, LVGL
# and the bench at OPT (-Os by default), the harness board.c; flashed, run,
# shown. LVGL from ~/src/lvgl, the configuration conf/lv_conf.h (that of
# the scope scene, clut-engine-proto). DEFS: more defines for the bench,
# such as -DRAW_END for line.c.
set -e
cd "$(dirname "$0")"
B=${2:-rbox}; OPT=${1:--Os}; L=$HOME/src/lvgl; O=obj$OPT; mkdir -p $O/lv
CC=arm-none-eabi-gcc; CF="-mcpu=cortex-m0plus -mthumb $OPT -ffunction-sections -fdata-sections"
INC="-DLV_CONF_INCLUDE_SIMPLE -Iconf -I$L -I$L/include -I$L/include/lvgl"
find $L/src -name '*.c' | xargs -P 16 -I{} sh -c 'o='$O'/lv/$(echo {} | md5sum | cut -c1-12).o; [ -f $o ] || '$CC' '"$CF"' '"$INC"' -w -c {} -o $o'
$CC $CF $INC $DEFS -Wall -c $B.c -o $O/$B.o
$CC $CF -c board.c -o $O/board.o
$CC $CF -nostartfiles --specs=nano.specs --specs=nosys.specs -T g0b1.ld -Wl,--gc-sections -Wl,--no-warn-rwx-segments $O/board.o $O/$B.o $O/lv/*.o -o $O/$B.elf
arm-none-eabi-size -A $O/$B.elf | awk '/^\.(text|data|bss) /{printf " %s %s", $1, $2} END {print ""}'
arm-none-eabi-nm -C -S --size-sort $O/$B.elf | awk '$4 ~ /draw_sw_fill|draw_sw_border|lv_draw_rect|lv_draw_sw_rect|circ_|sw_mask|lv_draw_sw_mask_radius|blend|draw_sw_line|lv_draw_line|lv_line/ {printf "  %s %d bytes\n", $4, strtonum("0x" $2)}' | tail -15
python3 show_$B.py $(../nucleo/board/run.sh $O/$B.elf)

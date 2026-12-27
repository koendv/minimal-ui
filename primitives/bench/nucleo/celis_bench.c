/*
 * The thick line, three ways, into a frame buffer of 240 x 240 on the
 * Nucleo-G0B1RE (board/board.c: 64 MHz, TIM2), the code in flash:
 * kind 0 primitives' line by rows, 1 Celis's by steps (nano9_raster), 2
 * Celis's by the true width; all 3 levels. A line of 100 pixels from the
 * pixel (120, 120) at 0, 30, 45 and 70 degrees, 3 and 17 wide. The buffer
 * cleared before each, not timed.
 *
 * Per case c (0 to 7: the angle by 2, the width): v[3c + k] the cycles of
 * kind k. v[24 + k] the lit pixels of kind k at 45 degrees, width 17.
 */
#include <stdint.h>
#include <string.h>

#include "board/bench.h"

#define SW 240
#define SH 240

void rs_cmp_frame(int32_t kind, int32_t ax, int32_t ay, int32_t bx, int32_t by, int32_t w, uint8_t *buf, int32_t width, int32_t height);

static uint8_t fb[SW * SH] __attribute__((aligned(4)));

static const int16_t ends[4][2] = {{220, 120}, {207, 70}, {191, 49}, {154, 26}};
static const int8_t widths[2] = {3, 17};

void bench_run(uint32_t *v)
{
    for (int c = 0; c < 8; c++) {
        int ex = ends[c / 2][0], ey = ends[c / 2][1], w = widths[c % 2];
        for (int k = 0; k < 3; k++) {
            memset(fb, 0, sizeof fb);
            uint32_t t0 = cycles();
            rs_cmp_frame(k, 120, 120, ex, ey, w, fb, SW, SH);
            v[3 * c + k] = cycles() - t0;
            if (c == 5) {
                uint32_t lit = 0;
                for (int i = 0; i < SW * SH; i++)
                    lit += fb[i] != 0;
                v[24 + k] = lit;
            }
        }
    }
}

/*
 * The thick line (primitives, line.rs), by rows and by Murphy's walk, at 3
 * levels, into a frame buffer of 240 x 240 on the Nucleo-G0B1RE
 * (board/board.c: 64 MHz, TIM2), the code in flash. A line of 100
 * pixels from the centre at 0, 30, 45 and 70 degrees, 2, 8 and 16 pixels
 * wide. The buffer cleared before each, not timed.
 *
 * Per case c (0 to 11, the angle by 3, the width): v[2c] rows, cycles;
 * v[2c + 1] the second way, SECOND (rs_line_frame's `how`): 1 Murphy's
 * walk (the default), 2 the columns, 3 draw, the fewer scan lines, 4 the
 * slab (its ends cut straight: its frames differ from the rows' at the
 * ends). v[24] the cases whose two frames differ; v[25]
 * the checksum of all rows frames; v[26 + k] the lit pixels at 30 degrees,
 * width k.
 */
#include <stdint.h>
#include <string.h>

#include "board/bench.h"

#ifndef SECOND
#define SECOND 1
#endif

#define SW 240
#define SH 240

void rs_line_frame(int32_t ax2, int32_t ay2, int32_t bx2, int32_t by2, int32_t w, uint8_t *buf, int32_t width, int32_t height, int32_t murphy);

static uint8_t fa[SW * SH] __attribute__((aligned(4)));
static uint8_t fb[SW * SH] __attribute__((aligned(4)));

/* the ends, doubled: the centre (241, 241) plus 200 at the angle, y up */
static const int16_t ends[4][2] = {{441, 241}, {414, 141}, {382, 100}, {309, 53}};
static const int8_t widths[3] = {2, 8, 16};

static uint32_t hash(const uint8_t *p, int n, uint32_t h)
{
    for (int i = 0; i < n; i++)
        h = (h ^ p[i]) * 16777619u;
    return h;
}

void bench_run(uint32_t *v)
{
    v[25] = 2166136261u;
    for (int c = 0; c < 12; c++) {
        int ex = ends[c / 3][0], ey = ends[c / 3][1], w = widths[c % 3];
        memset(fa, 0, sizeof fa);
        uint32_t t0 = cycles();
        rs_line_frame(241, 241, ex, ey, w, fa, SW, SH, 0);
        v[2 * c] = cycles() - t0;
        memset(fb, 0, sizeof fb);
        t0 = cycles();
        rs_line_frame(241, 241, ex, ey, w, fb, SW, SH, SECOND);
        v[2 * c + 1] = cycles() - t0;
        v[24] += memcmp(fa, fb, sizeof fa) != 0;
        v[25] = hash(fa, sizeof fa, v[25]);
        if (c / 3 == 1) {
            uint32_t lit = 0;
            for (int i = 0; i < SW * SH; i++)
                lit += fa[i] != 0;
            v[26 + c % 3] = lit;
        }
    }
}

/*
 * The rounded box (primitives, rbox.rs), 3 levels, into a frame buffer of
 * 240 x 240 on the Nucleo-G0B1RE (board/board.c: 64 MHz, TIM2), the code
 * in flash. The cases of rs_rbox_frame, 0 to 7: the button, the pill, the
 * panel, the plain box, the corners alone. The buffer cleared before
 * each, not timed.
 *
 * v[c] case c, cycles, the best of 3; v[11] the checksum of the frames of
 * cases 0 to 5 and 8 to 10; v[12] cases 0 and 1 the same frame, and 3
 * and 4.
 */
#include <stdint.h>
#include <string.h>

#include "board/bench.h"

#define SW 240
#define SH 240

void rs_rbox_frame(int32_t c, uint8_t *buf, int32_t width, int32_t height);

static uint8_t fb[SW * SH] __attribute__((aligned(4)));
static uint32_t sums[11];

static uint32_t hash(const uint8_t *p, int n, uint32_t h)
{
    for (int i = 0; i < n; i++)
        h = (h ^ p[i]) * 16777619u;
    return h;
}

void bench_run(uint32_t *v)
{
    v[11] = 2166136261u;
    for (int c = 0; c < 11; c++) {
        uint32_t best = 0xffffffffu;
        for (int k = 0; k < 3; k++) {
            memset(fb, 0, sizeof fb);
            uint32_t t0 = cycles();
            rs_rbox_frame(c, fb, SW, SH);
            uint32_t t = cycles() - t0;
            if (t < best)
                best = t;
        }
        v[c] = best;
        sums[c] = hash(fb, sizeof fb, 2166136261u);
        if (c < 6 || c > 7)
            v[11] = hash(fb, sizeof fb, v[11]);
    }
    v[12] = (sums[0] == sums[1]) + 2 * (sums[3] == sums[4]);
}

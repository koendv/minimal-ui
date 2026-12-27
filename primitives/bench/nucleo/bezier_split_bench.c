/*
 * The split of the i32 quadratic Bézier (primitives, bezier.rs, split), on the
 * Nucleo-G0B1RE (board/board.c: 64 MHz, TIM2), the code in flash:
 * stage 0 the samples alone, 1 with each chord set up, 2 the whole walk,
 * no pixel written, 3 the whole draw into a frame buffer of 240 x 240. The
 * curves of bez_bench.c.
 *
 * v[8c + 4m + s]: curve c, mode m (0 aliased, 1 anti-aliased), stage s,
 * cycles.
 */
#include <stdint.h>
#include <string.h>

#include "board/bench.h"

#define SW 240
#define SH 240

int64_t rs_bez_split(int32_t stage, int32_t x0, int32_t y0, int32_t x1, int32_t y1, int32_t x2, int32_t y2, int32_t aa, uint8_t *buf, int32_t width, int32_t height);

static uint8_t fb[SW * SH] __attribute__((aligned(4)));
volatile int64_t sink;

static const int16_t curves[4][6] = {
    {20, 180, 120, 120, 220, 180},
    {20, 220, 120, -180, 220, 220},
    {40, 40, 220, 120, 40, 200},
    {100, 100, 140, 80, 150, 130},
};

void bench_run(uint32_t *v)
{
    for (int c = 0; c < 4; c++) {
        const int16_t *p = curves[c];
        for (int m = 0; m < 2; m++)
            for (int s = 0; s < 4; s++) {
                memset(fb, 0, sizeof fb);
                uint32_t t0 = cycles();
                sink = rs_bez_split(s, p[0], p[1], p[2], p[3], p[4], p[5], m, fb, SW, SH);
                v[8 * c + 4 * m + s] = cycles() - t0;
            }
    }
}

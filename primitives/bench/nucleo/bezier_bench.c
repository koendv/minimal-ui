/*
 * nano9_raster's integer quadratic Bézier, as written (i128), and the same
 * algorithm at i64 and at i32 (primitives, bezier.rs), into a frame buffer of
 * 240 x 240 at 3 levels, on the Nucleo-G0B1RE (board/board.c:
 * 64 MHz, TIM2), the code in flash. Four curves, aliased and anti-aliased.
 * The buffer cleared before each, not timed.
 *
 * Per curve c (0 to 3) and mode m (0 aliased, 1 anti-aliased): v[6c + 3m +
 * k] the cycles of kind k (0 i128, 1 i64, 2 i32). v[24 + c] the lit pixels
 * of curve c, anti-aliased, i128. v[28] the frames where i64 differs from
 * i128; v[29] the pixels where i32 differs from i128.
 */
#include <stdint.h>
#include <string.h>

#include "board/bench.h"

#define SW 240
#define SH 240

void rs_bez_frame(int32_t kind, int32_t x0, int32_t y0, int32_t x1, int32_t y1, int32_t x2, int32_t y2, int32_t aa, uint8_t *buf, int32_t width, int32_t height);

static uint8_t f0[SW * SH] __attribute__((aligned(4)));
static uint8_t fk[SW * SH] __attribute__((aligned(4)));

static const int16_t curves[4][6] = {
    {20, 180, 120, 120, 220, 180},  /* a gentle arc across the screen */
    {20, 220, 120, -180, 220, 220}, /* a strong arch */
    {40, 40, 220, 120, 40, 200},    /* a sharp turn */
    {100, 100, 140, 80, 150, 130},  /* a small curve */
};

void bench_run(uint32_t *v)
{
    for (int c = 0; c < 4; c++) {
        const int16_t *p = curves[c];
        for (int m = 0; m < 2; m++) {
            for (int k = 0; k < 3; k++) {
                uint8_t *f = k == 0 ? f0 : fk;
                memset(f, 0, SW * SH);
                uint32_t t0 = cycles();
                rs_bez_frame(k, p[0], p[1], p[2], p[3], p[4], p[5], m, f, SW, SH);
                v[6 * c + 3 * m + k] = cycles() - t0;
                if (k == 1)
                    v[28] += memcmp(f0, fk, SW * SH) != 0;
                if (k == 2)
                    for (int i = 0; i < SW * SH; i++)
                        v[29] += f0[i] != fk[i];
            }
            if (m == 1) {
                uint32_t lit = 0;
                memset(f0, 0, SW * SH);
                rs_bez_frame(0, p[0], p[1], p[2], p[3], p[4], p[5], 1, f0, SW, SH);
                for (int i = 0; i < SW * SH; i++)
                    lit += f0[i] != 0;
                v[24 + c] = lit;
            }
        }
    }
}

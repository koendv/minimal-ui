/*
 * The rounded box, the primitives' (rs_rbox_frame, a byte pair << 4 |
 * level) against minimal-draw's (rs_rbox_draw) at 8 and 4 bpp, the same
 * cases and coordinates, into a frame of 240 x 240 on the Nucleo-G0B1RE
 * (board/board.c: 64 MHz, TIM2), the code in flash. VAR at compile time:
 * 0 the primitives', 1 minimal-draw at 8 bpp, 2 at 4 bpp. The buffer
 * cleared before each case, not timed.
 *
 * v[c] case c, cycles, the best of 3; v[11 + c] its stack in bytes, the
 * stack painted below the call before each case; v[22] the checksum of
 * the frames of cases 0 to 5 and 8 to 10.
 */
#include <stdint.h>
#include <string.h>

#include "board/bench.h"

#ifndef VAR
#define VAR 0
#endif

void rs_rbox_frame(int32_t c, uint8_t *buf, int32_t width, int32_t height);
void rs_rbox_draw(int32_t c, int32_t bpp, uint8_t *buf);

static uint8_t fb[240 * 240] __attribute__((aligned(4)));

#define PAINT 512 /* words */

static uint32_t hash(const uint8_t *p, int n, uint32_t h)
{
    for (int i = 0; i < n; i++)
        h = (h ^ p[i]) * 16777619u;
    return h;
}

static void run(int c)
{
#if VAR == 0
    rs_rbox_frame(c, fb, 240, 240);
#else
    rs_rbox_draw(c, VAR == 1 ? 8 : 4, fb);
#endif
}

void bench_run(uint32_t *v)
{
    v[22] = 2166136261u;
    for (int c = 0; c < 11; c++) {
        uint32_t best = 0xffffffffu, stack = 0;
        for (int k = 0; k < 3; k++) {
            memset(fb, 0, sizeof fb);
            uint32_t sp;
            __asm volatile("mov %0, sp" : "=r"(sp));
            volatile uint32_t *low = (uint32_t *)(sp - 8) - PAINT;
            for (int i = 0; i < PAINT; i++)
                low[i] = 0xA5A5A5A5u;
            uint32_t t0 = cycles();
            run(c);
            uint32_t t = cycles() - t0;
            int i = 0;
            while (i < PAINT && low[i] == 0xA5A5A5A5u)
                i++;
            uint32_t used = (PAINT - i) * 4 + 8;
            if (used > stack)
                stack = used;
            if (t < best)
                best = t;
        }
        v[c] = best;
        v[11 + c] = stack;
        if (c < 6 || c > 7)
            v[22] = hash(fb, sizeof fb, v[22]);
    }
}

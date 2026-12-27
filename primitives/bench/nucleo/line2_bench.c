/*
 * The thick line, the primitives' (rs_line_step with bpp 0, a byte pair
 * << 4 | level) against minimal-draw's at 8 and 4 bpp, the same cases,
 * all by draw (columns where steep), into a frame of 240 x 240 on the
 * Nucleo-G0B1RE (board/board.c: 64 MHz, TIM2), the code in flash. VAR at
 * compile time: 0 the primitives', 1 minimal-draw at 8 bpp, 2 at 4 bpp.
 * The buffer cleared before each case, not timed.
 *
 * Cases (ffi's rs_line_step): 0 to 11 a line of 100 pixels from the
 * centre, the angle 0, 30, 45, 70 by 3, the width 2, 8, 16; 12 the line
 * at 70 degrees, width 8, in strips of 16 rows (the primitives': whole);
 * 13 a fan of 24 lines, widths 1 to 12; 14 the line of 12 by rows in
 * strips of 16 rows (the primitives': whole, by rows).
 *
 * v[c] case c, cycles, the best of 3; v[15 + c] its stack in bytes, the
 * stack painted below the call before each case; v[30] the checksum of
 * the levels of all frames: at VAR 0 the bytes mapped to minimal-draw's
 * indices at 8 bpp (level l to 6 - l), so VAR 0 and 1 the same where the
 * levels are; v[31] the checksum of the bytes.
 */
#include <stdint.h>
#include <string.h>

#include "board/bench.h"

#ifndef VAR
#define VAR 0
#endif

#define CASES 15

void rs_line_step(int32_t c, int32_t bpp, uint8_t *buf);

static uint8_t fb[240 * 240] __attribute__((aligned(4)));

#define PAINT 512 /* words */

static uint32_t hash(const uint8_t *p, int n, uint32_t h)
{
    for (int i = 0; i < n; i++)
        h = (h ^ p[i]) * 16777619u;
    return h;
}

static uint32_t hash_levels(const uint8_t *p, int n, uint32_t h)
{
    for (int i = 0; i < n; i++) {
        uint8_t b = p[i];
#if VAR == 0
        b = b ? 6 - (b & 15) : 0;
#endif
        h = (h ^ b) * 16777619u;
    }
    return h;
}

void bench_run(uint32_t *v)
{
    v[30] = v[31] = 2166136261u;
    int bpp = VAR == 0 ? 0 : VAR == 1 ? 8 : 4;
    for (int c = 0; c < CASES; c++) {
        uint32_t best = 0xffffffffu, stack = 0;
        for (int k = 0; k < 3; k++) {
            memset(fb, 0, sizeof fb);
            uint32_t sp;
            __asm volatile("mov %0, sp" : "=r"(sp));
            volatile uint32_t *low = (uint32_t *)(sp - 8) - PAINT;
            for (int i = 0; i < PAINT; i++)
                low[i] = 0xA5A5A5A5u;
            uint32_t t0 = cycles();
            rs_line_step(c, bpp, fb);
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
        v[15 + c] = stack;
        v[30] = hash_levels(fb, sizeof fb, v[30]);
        v[31] = hash(fb, sizeof fb, v[31]);
    }
}

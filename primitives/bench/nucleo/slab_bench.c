/*
 * The slab (step 3 of the port), the primitives' (rs_slab_step with bpp 0,
 * a byte pair << 4 | level, rows only) against minimal-draw's at 8 and 4
 * bpp, the cases of ../slab_cases.rs, into a frame of 240 x 240 on the
 * Nucleo-G0B1RE (board/board.c: 64 MHz, TIM2), the code in flash. VAR at
 * compile time: 0 the primitives', 1 minimal-draw at 8 bpp, 2 at 4 bpp.
 * The buffer cleared before each case, not timed.
 *
 * v[c], c < 19: case c, cycles, the best of 3; v[19] the stack at most of
 * cases 0 to 13, v[20] of 14 to 18, bytes, the stack painted below the
 * call before each case; v[30] the checksum of the levels of the frames of
 * cases 0 to 13: at VAR 0 the bytes mapped to minimal-draw's indices at 8
 * bpp (level l to 6 - l), so VAR 0 and 1 the same where the levels are;
 * v[31] the checksum of the bytes of all frames. v[21] 1 where the traces
 * by draw are the bytes by rows, v[22] the slabs in strips those of the
 * whole frame, v[23] the lines in strips.
 *
 * With -DSCAN (VAR 1 and 2): the line cases 0 to 11 by rows (v[c]) and by
 * cols (v[12 + c]), cycles; v[24] their stack at most; v[25] the cases
 * whose bytes by rows and by cols differ, a bit a case; v[26] those whose
 * bytes by draw differ from those by rows. draw's choice not in the bytes:
 * its time in the default build.
 */
#include <stdint.h>
#include <string.h>

#include "board/bench.h"

#ifndef VAR
#define VAR 0
#endif

#define CASES 19

void rs_trace_setup(void);
void rs_slab_step(int32_t c, int32_t bpp, uint8_t *buf);

static uint8_t fb[240 * 240] __attribute__((aligned(4)));

#define PAINT 512 /* words */

static uint32_t hash(const uint8_t *p, int n, uint32_t h)
{
    for (int i = 0; i < n; i++)
        h = (h ^ p[i]) * 16777619u;
    return h;
}

#ifndef SCAN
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
#endif

static uint32_t once(int c, int bpp)
{
    memset(fb, 0, sizeof fb);
    rs_slab_step(c, bpp, fb);
    return hash(fb, sizeof fb, 2166136261u);
}

static uint32_t timed(int c, int bpp, uint32_t *stack)
{
    uint32_t best = 0xffffffffu;
    for (int k = 0; k < 3; k++) {
        memset(fb, 0, sizeof fb);
        uint32_t sp;
        __asm volatile("mov %0, sp" : "=r"(sp));
        volatile uint32_t *low = (uint32_t *)(sp - 8) - PAINT;
        for (int i = 0; i < PAINT; i++)
            low[i] = 0xA5A5A5A5u;
        uint32_t t0 = cycles();
        rs_slab_step(c, bpp, fb);
        uint32_t t = cycles() - t0;
        int i = 0;
        while (i < PAINT && low[i] == 0xA5A5A5A5u)
            i++;
        uint32_t used = (PAINT - i) * 4 + 8;
        if (used > *stack)
            *stack = used;
        if (t < best)
            best = t;
    }
    return best;
}

#ifdef SCAN
void bench_run(uint32_t *v)
{
    rs_trace_setup();
    int bpp = VAR == 1 ? 8 : 4;
    v[24] = v[25] = v[26] = 0;
    for (int c = 0; c < 12; c++) {
        v[c] = timed(19 + c, bpp, &v[24]);
        v[12 + c] = timed(31 + c, bpp, &v[24]);
        uint32_t r = once(19 + c, bpp), k = once(31 + c, bpp), d = once(c, bpp);
        v[25] |= (r != k) << c;
        v[26] |= (d != r) << c;
    }
}
#else
void bench_run(uint32_t *v)
{
    rs_trace_setup();
    v[19] = v[20] = 0;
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
            rs_slab_step(c, bpp, fb);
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
        uint32_t *s = &v[c < 14 ? 19 : 20];
        if (stack > *s)
            *s = stack;
        if (c < 14)
            v[30] = hash_levels(fb, sizeof fb, v[30]);
        v[31] = hash(fb, sizeof fb, v[31]);
    }
    v[21] = v[22] = v[23] = 0;
    if (bpp) {
        v[21] = once(14, bpp) == once(15, bpp);
        v[22] = once(17, bpp) == once(14, bpp);
        v[23] = once(18, bpp) == once(16, bpp);
    }
}
#endif

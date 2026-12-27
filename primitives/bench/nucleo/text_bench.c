/*
 * Text (step 2 of the port), minimal-ui's Canvas at 2 bpp (rs_text_step
 * with bpp 0) against minimal-draw's at 8 and 4 bpp, the cases of
 * ../text_cases.rs, into a frame of 240 x 240 on the Nucleo-G0B1RE
 * (board/board.c: 64 MHz, TIM2), the code in flash. VAR at compile time: 0
 * the Canvas, 1 minimal-draw at 8 bpp, 2 at 4 bpp. The buffer cleared
 * before each case, not timed.
 *
 * v[c], c < 2: case c, cycles, the best of 3; v[8] the stack at most,
 * bytes, the stack painted below the call before each case; v[30] the
 * checksum of the levels of all frames, a byte a pixel: the Canvas's codes,
 * minimal-draw's indices through the inks (1, 2, 3 and 4, 5, 6 the levels
 * 3, 2, 1), so the three VARs the same; v[31] the checksum of the bytes of
 * all frames.
 */
#include <stdint.h>
#include <string.h>

#include "board/bench.h"

#ifndef VAR
#define VAR 0
#endif

#define CASES 2

void rs_text_step(int32_t c, int32_t bpp, uint8_t *buf);

static uint8_t fb[240 * 240] __attribute__((aligned(4)));

#define PAINT 512 /* words */

static uint32_t hash(const uint8_t *p, int n, uint32_t h)
{
    for (int i = 0; i < n; i++)
        h = (h ^ p[i]) * 16777619u;
    return h;
}

/* the level of pixel i */
static uint8_t level(int i)
{
#if VAR == 0
    return (fb[i >> 2] >> (6 - 2 * (i & 3))) & 3;
#else
#if VAR == 1
    uint8_t x = fb[i];
#else
    uint8_t x = i & 1 ? fb[i >> 1] & 15 : fb[i >> 1] >> 4;
#endif
    return x ? 3 - (x - 1) % 3 : 0;
#endif
}

void bench_run(uint32_t *v)
{
    v[8] = 0;
    v[30] = v[31] = 2166136261u;
    int bpp = VAR == 0 ? 0 : VAR == 1 ? 8 : 4;
    for (int c = 0; c < CASES; c++) {
        uint32_t best = 0xffffffffu;
        for (int k = 0; k < 3; k++) {
            memset(fb, 0, sizeof fb);
            uint32_t sp;
            __asm volatile("mov %0, sp" : "=r"(sp));
            volatile uint32_t *low = (uint32_t *)(sp - 8) - PAINT;
            for (int i = 0; i < PAINT; i++)
                low[i] = 0xA5A5A5A5u;
            uint32_t t0 = cycles();
            rs_text_step(c, bpp, fb);
            uint32_t t = cycles() - t0;
            int i = 0;
            while (i < PAINT && low[i] == 0xA5A5A5A5u)
                i++;
            uint32_t used = (PAINT - i) * 4 + 8;
            if (used > v[8])
                v[8] = used;
            if (t < best)
                best = t;
        }
        v[c] = best;
        for (int i = 0; i < 240 * 240; i++)
            v[30] = (v[30] ^ level(i)) * 16777619u;
        v[31] = hash(fb, sizeof fb, v[31]);
    }
}

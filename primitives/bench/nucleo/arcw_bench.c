/*
 * The arc replaced (CLUT-ENGINE-PLAN.md): minimal-draw's arc before and
 * after, the cases of ../arc_watch_cases.rs, into a frame of 240 x 240 on
 * the Nucleo-G0B1RE (board/board.c: 64 MHz, TIM2), the code in flash. VAR
 * at compile time: 0 the old arc at 8 bpp, 1 at 4 bpp, 2 the new arc at 8
 * bpp, 3 at 4 bpp. The buffer cleared before each case, not timed.
 *
 * v[c], c < 15: case c, cycles, the best of 3; v[16] the stack at most,
 * bytes, the stack painted below the call before each case; v[30] the
 * checksum of the bytes of every case but 12, v[31] of all frames: case 12
 * a half turn, where the old arc leaves out the samples on the start's
 * line.
 */
#include <stdint.h>
#include <string.h>

#include "board/bench.h"

#ifndef VAR
#define VAR 0
#endif

#define CASES 15

void rs_arcw_step(int32_t c, int32_t var, uint8_t *buf);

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
        h = (h ^ b) * 16777619u;
    }
    return h;
}

void bench_run(uint32_t *v)
{
    v[16] = 0;
    v[30] = v[31] = 2166136261u;
    int var = VAR;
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
            rs_arcw_step(c, var, fb);
            uint32_t t = cycles() - t0;
            int i = 0;
            while (i < PAINT && low[i] == 0xA5A5A5A5u)
                i++;
            uint32_t used = (PAINT - i) * 4 + 8;
            if (used > v[16])
                v[16] = used;
            if (t < best)
                best = t;
        }
        v[c] = best;
        if (c != 12)
            v[30] = hash_levels(fb, sizeof fb, v[30]);
        v[31] = hash(fb, sizeof fb, v[31]);
    }
}

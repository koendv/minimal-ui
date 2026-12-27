/*
 * The ring by Ring and by two Wu circles (primitives, wu_ring.rs), both at 3
 * levels, into a frame buffer of 240 x 240 on the Nucleo-G0B1RE
 * (board/board.c: 64 MHz, TIM2), the code in flash. The buffer
 * cleared before each, not timed.
 *
 * Per case c (0 to 3): v[7c + 0] Ring, cycles; v[7c + 1] the Wu ring, each
 * row computed once, written above and below; v[7c + 2] the Wu ring, the
 * halves computed apart; v[7c + 3] the checksum of Ring's frame, v[7c + 4]
 * of the Wu ring's (both Wu runs the same, else v[29] counts);
 * v[7c + 5] the pixels where the two differ, v[7c + 6] the lit pixels
 * (either). v[28] the largest difference in levels.
 */
#include <stdint.h>
#include <string.h>

#include "board/bench.h"

#define SW 240
#define SH 240

void rs_ring_frame(int32_t cx2, int32_t cy2, int32_t r, int32_t w, uint8_t *buf, int32_t width, int32_t height);
void rs_wu_frame(int32_t cx2, int32_t cy2, int32_t r, int32_t w, uint8_t *buf, int32_t width, int32_t height, int32_t halves);

static uint8_t fa[SW * SH] __attribute__((aligned(4)));
static uint8_t fb[SW * SH] __attribute__((aligned(4)));

static const struct { int cx2, cy2, r, w; } cases[4] = {
    {241, 241, 10, 2},   /* a button's ring */
    {241, 241, 40, 5},   /* an icon outline */
    {241, 241, 100, 12}, /* a progress ring */
    {241, 241, 30, 60},  /* a disc */
};

static uint32_t hash(const uint8_t *p, int n)
{
    uint32_t h = 2166136261u;
    for (int i = 0; i < n; i++)
        h = (h ^ p[i]) * 16777619u;
    return h;
}

void bench_run(uint32_t *v)
{
    for (int c = 0; c < 4; c++) {
        uint32_t *u = v + 7 * c;
        int cx2 = cases[c].cx2, cy2 = cases[c].cy2, r = cases[c].r, w = cases[c].w;
        memset(fa, 0, sizeof fa);
        uint32_t t0 = cycles();
        rs_ring_frame(cx2, cy2, r, w, fa, SW, SH);
        u[0] = cycles() - t0;
        u[3] = hash(fa, sizeof fa);
        memset(fb, 0, sizeof fb);
        t0 = cycles();
        rs_wu_frame(cx2, cy2, r, w, fb, SW, SH, 0);
        u[1] = cycles() - t0;
        u[4] = hash(fb, sizeof fb);
        uint32_t d = 0, lit = 0;
        for (int i = 0; i < SW * SH; i++) {
            int a = fa[i] & 15, b = fb[i] & 15, e = a > b ? a - b : b - a;
            d += e != 0;
            lit += (a | b) != 0;
            if ((uint32_t)e > v[28])
                v[28] = (uint32_t)e;
        }
        u[5] = d;
        u[6] = lit;
        memset(fb, 0, sizeof fb);
        t0 = cycles();
        rs_wu_frame(cx2, cy2, r, w, fb, SW, SH, 1);
        u[2] = cycles() - t0;
        v[29] += hash(fb, sizeof fb) != u[4];
    }
}

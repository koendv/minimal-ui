/*
 * The ring (primitives, rs_ring_*) on the Nucleo-G0B1RE (board/board.c:
 * 64 MHz, TIM2): a 240 x 240 screen in strips of 24 rows, the strip
 * cleared, the ring's rows drawn, timed.
 *
 * Per case c (0 to 3): v[6c + 0] the row, cycles over the 240 rows;
 * v[6c + 1] the checksum of its strips; v[6c + 2] the walks alone
 * (rs_ring_walks); v[6c + 3] the walks and the bands (rs_ring_row_bands);
 * v[6c + 4] the walks and the fills (rs_ring_row_fills); v[6c + 5] the rows
 * the ring touches; v[24 + c] the lit pixels. v[28] the size of the ring;
 * v[29] 240 rows missing the ring; v[30] 240 empty calls (rs_ring_nop).
 * (The floor and the ceiling: results-1.txt.)
 */
#include <stdint.h>
#include <string.h>

#include "board/bench.h"

#define SW 240
#define SH 240
#define STRIP 24

uint32_t rs_ring_size(void);
void rs_ring_init(void *g, int32_t cx2, int32_t cy2, int32_t r, int32_t w, uint8_t pair);
void rs_ring_row(void *g, int32_t y, uint8_t *row, int32_t width);
int32_t rs_ring_direct(const void *g, int32_t x, int32_t y);
void rs_ring_walks(void *g, int32_t y, uint8_t *row, int32_t width);
void rs_ring_nop(void *g, int32_t y, uint8_t *row, int32_t width);
void rs_ring_row_bands(void *g, int32_t y, uint8_t *row, int32_t width);
void rs_ring_row_fills(void *g, int32_t y, uint8_t *row, int32_t width);
typedef void (*row_fn)(void *g, int32_t y, uint8_t *row, int32_t width);

static uint8_t strip[STRIP * SW] __attribute__((aligned(4)));
static uint8_t lit[SH];
static uint32_t rs_store[32];

#define CASES 4
static const struct { int cx2, cy2, r, w; } cases[CASES] = {
    {241, 241, 10, 2},   /* a button's ring */
    {241, 241, 40, 5},   /* an icon outline */
    {241, 241, 100, 12}, /* a progress ring */
    {241, 241, 30, 60},  /* a disc */
};

static uint32_t hash(uint32_t h, const uint8_t *p, int n)
{
    for (int i = 0; i < n; i++)
        h = (h ^ p[i]) * 16777619u;
    return h;
}

/* the ring drawn over the screen in strips; cycles of the rows alone */
static uint32_t run(row_fn f, int c, int cy2, uint32_t *h, int count)
{
    void *gp = rs_store;
    rs_ring_init(gp, cases[c].cx2, cy2, cases[c].r, cases[c].w, 3);
    uint32_t t = 0;
    for (int s = 0; s < SH / STRIP; s++) {
        memset(strip, 0, sizeof strip);
        uint32_t t0 = cycles();
        for (int j = 0; j < STRIP; j++) {
            int y = s * STRIP + j;
            f(gp, y, strip + j * SW, SW);
        }
        t += cycles() - t0;
        *h = hash(*h, strip, sizeof strip);
        if (count)
            for (int j = 0; j < STRIP; j++) {
                int n = 0;
                for (int x = 0; x < SW; x++)
                    n += strip[j * SW + x] != 0;
                lit[s * STRIP + j] = (uint8_t)n;
            }
    }
    return t;
}

void bench_run(uint32_t *v)
{
    v[28] = rs_ring_size();
    for (int c = 0; c < CASES; c++) {
        uint32_t h = 2166136261u, h2 = 0;
        uint32_t *u = v + 6 * c;
        u[0] = run(rs_ring_row, c, cases[c].cy2, &h, 1);
        u[1] = h;
        u[2] = run(rs_ring_walks, c, cases[c].cy2, &h2, 0);
        u[3] = run(rs_ring_row_bands, c, cases[c].cy2, &h2, 0);
        u[4] = run(rs_ring_row_fills, c, cases[c].cy2, &h2, 0);
        uint32_t n = 0, rows = 0;
        for (int y = 0; y < SH; y++) {
            n += lit[y];
            rows += lit[y] != 0;
        }
        u[5] = rows;
        v[24 + c] = n;
    }
    /* rows that miss the ring: the ring's centre far below the screen */
    uint32_t h = 0;
    v[29] = run(rs_ring_row, 1, 2000, &h, 0);
    v[30] = run(rs_ring_nop, 1, 2000, &h, 0);
}

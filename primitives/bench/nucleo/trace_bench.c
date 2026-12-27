/*
 * The trace (primitives, trace.rs): four signals (a sine, a sine with
 * noise, a square wave, a chirp) across a frame buffer of 240 x 240 on the
 * Nucleo-G0B1RE (board/board.c: 64 MHz, TIM2), the code in flash. Each way
 * (0 a thick line a segment, 1 a slab a segment, 2 by columns), at 240
 * samples a column apart and 60 four apart, 1, 2 and 3 wide. The buffer
 * cleared before each frame, not timed. HOW (0 the lines, the default; 5
 * the polyline) the way of v[c + 1]; the slabs (1), the columns (2), the
 * vertical lines (6, at 240 samples only) by WAYS=0,1,2 and so on.
 *
 * v[c], c = 9 sh/2 + 3 w' + k (w' = w - 1, k the way of WAYS): the four
 * traces, cycles; v[18 + c], c < 9, the pixels lit at 240 samples. The lines' time split,
 * width 2: v[27] Line::new alone, v[28] with draw's setup, at 240
 * samples; v[29], v[30] the same at 60.
 */
#include <stdint.h>
#include <string.h>

#include "board/bench.h"

#define SW 240
#define SH 240

void rs_trace_setup(void);
void rs_trace_frame(int32_t how, int32_t sh, int32_t w, uint8_t *buf, int32_t width, int32_t height);

static uint8_t fb[SW * SH] __attribute__((aligned(4)));

#ifndef WAYS
#define WAYS 0, 5, 1
#endif
static const int ways[3] = {WAYS};

void bench_run(uint32_t *v)
{
    rs_trace_setup();
    for (int c = 0; c < 18; c++) {
        int sh = c / 9 * 2, w = c % 9 / 3 + 1, how = ways[c % 3];
        memset(fb, 0, sizeof fb);
        uint32_t t0 = cycles();
        rs_trace_frame(how, sh, w, fb, SW, SH);
        v[c] = cycles() - t0;
        if (c < 9) {
            uint32_t lit = 0;
            for (int i = 0; i < SW * SH; i++)
                lit += fb[i] != 0;
            v[18 + c] = lit;
        }
    }
    for (int k = 0; k < 4; k++) {
        memset(fb, 0, sizeof fb);
        uint32_t t0 = cycles();
        rs_trace_frame(3 + k % 2, k / 2 * 2, 2, fb, SW, SH);
        v[27 + k] = cycles() - t0;
    }
}

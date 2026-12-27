/*
 * minimal-draw's writes (step 0 of the port, CLUT-ENGINE-PLAN.md) into a
 * frame of 240 x 240 on the Nucleo-G0B1RE (board/board.c: 64 MHz, TIM2),
 * the code in flash; the cases of ../ink_cases.rs. The frame prepared
 * before each case, not timed.
 *
 * v[c] case c, cycles, the best of 3, c < 23; v[23] the bytes of a frame,
 * v[24] of an ink; v[25] the pixels of the short runs; v[26] the checksum
 * of the frames after cases 0 to 17.
 */
#include <stdint.h>

#include "board/bench.h"

void rs_ink_prep(int32_t c, uint8_t *buf);
void rs_ink_run(int32_t c, uint8_t *buf);
int32_t rs_ink_cases(void);
uint32_t rs_ink_pixels(int32_t c);
uint32_t rs_ink_ram(int32_t which);

static uint8_t fb[240 * 240] __attribute__((aligned(4)));

void bench_run(uint32_t *v)
{
    int n = rs_ink_cases();
    v[26] = 2166136261u;
    for (int c = 0; c < n; c++) {
        uint32_t best = 0xffffffffu;
        for (int k = 0; k < 3; k++) {
            rs_ink_prep(c, fb);
            uint32_t t0 = cycles();
            rs_ink_run(c, fb);
            uint32_t t = cycles() - t0;
            if (t < best)
                best = t;
        }
        v[c] = best;
        if (c < 18)
            for (int i = 0; i < 240 * 240; i++)
                v[26] = (v[26] ^ fb[i]) * 16777619u;
    }
    v[23] = rs_ink_ram(0);
    v[24] = rs_ink_ram(1);
    v[25] = rs_ink_pixels(2);
}

/*
 * The rounded box of LVGL 9 (~/src/lvgl), the comparison of step 1 of the
 * port (CLUT-ENGINE-PLAN.md): the cases of ../nucleo/rbox2_bench.c, the
 * same coordinates, as objects without the theme's style (a background
 * colour, a radius; the frame a border of 1 or 2, no background). Rendered
 * by lv_refr_now into a buffer of 24 rows, RGB565, the flush reporting
 * ready only: the send left out. Each case: its area invalidated and
 * rendered, the object shown, then hidden; the case the difference, the
 * background's own cost taken out. The Nucleo-G0B1RE at 64 MHz (board.c),
 * the code in flash; the Sunton's ESP32-C3 at 160 MHz (sunton/sunton.ino).
 *
 * v[c] case c, cycles with the object, the best of 3; v[11 + c] the same,
 * the object hidden. The stack below the render painted before each:
 * v[30] the most of all cases; v[31] the heap in use, about.
 */
#include "lvgl.h"

#include "bench.h"

#define W 240
#define H 240
#define ROWS 24

static uint8_t buf[W * ROWS * 2];

static void flush(lv_display_t *d, const lv_area_t *a, uint8_t *px)
{
    (void)a;
    (void)px;
    lv_display_flush_ready(d);
}

#ifndef BENCH_KHZ
#define BENCH_KHZ 64000
#endif

static uint32_t tick(void)
{
    return cycles() / BENCH_KHZ;
}

static lv_obj_t *box(int x, int y, int w, int h, int r, int border)
{
    lv_obj_t *o = lv_obj_create(lv_screen_active());
    lv_obj_remove_style_all(o);
    lv_obj_set_pos(o, x, y);
    lv_obj_set_size(o, w, h);
    lv_obj_set_style_radius(o, r, 0);
    if (border) {
        lv_obj_set_style_border_width(o, border, 0);
        lv_obj_set_style_border_color(o, lv_color_hex(0xFFA500), 0);
        lv_obj_set_style_border_opa(o, LV_OPA_COVER, 0);
        lv_obj_set_style_bg_opa(o, LV_OPA_TRANSP, 0);
    } else {
        lv_obj_set_style_bg_color(o, lv_color_hex(0xFFA500), 0);
        lv_obj_set_style_bg_opa(o, LV_OPA_COVER, 0);
    }
    lv_obj_set_hidden(o, true);
    return o;
}

#define PAINT 1536 /* words */
static uint32_t most;

/* the area rendered, the stack below painted, its depth kept */
static uint32_t render(const lv_area_t *a)
{
    uint32_t sp;
#ifdef __riscv
    __asm volatile("mv %0, sp" : "=r"(sp));
#else
    __asm volatile("mov %0, sp" : "=r"(sp));
#endif
    volatile uint32_t *low = (uint32_t *)(sp - 8) - PAINT;
    for (int i = 0; i < PAINT; i++)
        low[i] = 0xA5A5A5A5u;
    lv_obj_invalidate_area(lv_screen_active(), a);
    uint32_t t0 = cycles();
    lv_refr_now(NULL);
    uint32_t t = cycles() - t0;
    int i = 0;
    while (i < PAINT && low[i] == 0xA5A5A5A5u)
        i++;
    uint32_t used = (PAINT - i) * 4 + 8;
    if (used > most)
        most = used;
    return t;
}

static uint32_t best(lv_obj_t **o, int n, const lv_area_t *a, int shown)
{
    for (int k = 0; k < n; k++) {
        if (shown)
            lv_obj_set_hidden(o[k], false);
        else
            lv_obj_set_hidden(o[k], true);
    }
    render(a); /* the layout and the caches settled */
    uint32_t b = 0xffffffffu;
    for (int k = 0; k < 3; k++) {
        uint32_t t = render(a);
        if (t < b)
            b = t;
    }
    for (int k = 0; k < n; k++)
        lv_obj_set_hidden(o[k], true);
    return b;
}

void bench_run(uint32_t *v)
{
    lv_init();
    lv_tick_set_cb(tick);
    lv_display_t *d = lv_display_create(W, H);
    lv_display_set_color_format(d, LV_COLOR_FORMAT_RGB565_SWAPPED);
    lv_display_set_buffers(d, buf, NULL, sizeof buf, LV_DISPLAY_RENDER_MODE_PARTIAL);
    lv_display_set_flush_cb(d, flush);
    lv_obj_set_style_bg_color(lv_screen_active(), lv_color_hex(0x000000), 0);
    lv_obj_set_style_bg_opa(lv_screen_active(), LV_OPA_COVER, 0);
    lv_refr_now(NULL);

    lv_obj_t *button = box(8, 104, 224, 32, 8, 0);
    lv_obj_t *pill = box(8, 104, 224, 32, 16, 0);
    lv_obj_t *panel = box(20, 60, 200, 120, 16, 0);
    lv_obj_t *plain = box(8, 104, 224, 32, 0, 0);
    lv_obj_t *frame2 = box(8, 104, 224, 32, 8, 2);
    lv_obj_t *frame1 = box(8, 104, 224, 32, 8, 1);
    lv_obj_t *top = box(8, 64, 224, 32, 8, 2);

    lv_area_t bt = {8, 104, 231, 135}, pa = {20, 60, 219, 179}, fm = {8, 64, 231, 135};
    struct {
        int c;
        lv_obj_t *o[2];
        int n;
        lv_area_t *a;
    } cases[] = {
        {0, {button}, 1, &bt}, {2, {pill}, 1, &bt}, {3, {panel}, 1, &pa}, {5, {plain}, 1, &bt},
        {8, {frame2}, 1, &bt}, {9, {frame1}, 1, &bt}, {10, {top, button}, 2, &fm},
    };
    for (unsigned i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        int c = cases[i].c;
        v[c] = best(cases[i].o, cases[i].n, cases[i].a, 1);
        v[11 + c] = best(cases[i].o, cases[i].n, cases[i].a, 0);
    }
    v[30] = most;
    lv_mem_monitor_t m;
    lv_mem_monitor(&m);
    v[31] = m.total_size - m.free_biggest_size;
}

/*
 * The thick line of LVGL 9 (~/src/lvgl), the comparison of step 2 of the
 * port (CLUT-ENGINE-PLAN.md): the cases of ../nucleo/line2_bench.c as
 * lv_line objects without the theme's style, the ends flat
 * (line_rounded off), the points on whole pixels: minimal-draw's doubled
 * coordinates halved and rounded, so a line a half pixel off at most. Each
 * object on the whole screen, its points in screen coordinates. Rendered
 * as rbox.c: lv_refr_now into a buffer of 24 rows, RGB565, the flush
 * reporting ready only; the line's area (its points' box and the width)
 * rendered with the object shown, then hidden; the case the difference.
 * The Nucleo-G0B1RE at 64 MHz (board.c), the Sunton's ESP32-C3 at 160 MHz
 * (sunton/, LINE).
 *
 * With -DRAW_END the ends left out, raw_end in the line's draw
 * descriptor, set in LV_EVENT_DRAW_DSC_BEGIN (lv_line has no style for
 * it): the two sides alone, cut by the line's area, the comparison of the
 * slab, step 3. LVGL unchanged.
 *
 * v[c] case c (0 to 11 the lines, 13 the fan of 24), cycles shown, the
 * best of 3; v[14 + c] hidden. v[30] the render's stack at most; v[31]
 * the heap in use, about.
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

/* minimal-draw's doubled coordinates, the cases' and the fan's */
static const int16_t ENDS[4][2] = {{441, 241}, {414, 141}, {382, 100}, {309, 53}};
static const int16_t FAN[24][5] = {
    {288, 240, 464, 240, 1}, {286, 228, 456, 182, 2}, {282, 216, 434, 128, 3}, {274, 206, 398, 82, 5},
    {264, 198, 352, 46, 8},  {252, 194, 298, 24, 12}, {240, 192, 240, 16, 1},  {229, 194, 183, 24, 2},
    {217, 198, 129, 46, 3},  {207, 206, 83, 82, 5},   {199, 216, 47, 128, 8},  {195, 228, 25, 182, 12},
    {193, 240, 17, 240, 1},  {195, 251, 25, 297, 2},  {199, 263, 47, 351, 3},  {207, 273, 83, 397, 5},
    {217, 281, 129, 433, 8}, {229, 285, 183, 455, 12}, {240, 287, 240, 463, 1}, {252, 285, 298, 455, 2},
    {264, 281, 352, 433, 3}, {274, 273, 398, 397, 5},  {282, 263, 434, 351, 8},  {286, 251, 456, 297, 12},
};

/* a doubled coordinate to a pixel's, LVGL's: the centre 2x + 1 to x, a
 * corner 2x to x, rounded up */
static int px(int d)
{
    return d / 2;
}

static lv_point_precise_t pts[12 + 24][2];

#ifdef RAW_END
static void raw_end(lv_event_t *e)
{
    lv_draw_line_dsc_t *d = lv_draw_dsc_get_line_dsc(lv_event_get_draw_dsc(e));
    if (d)
        d->raw_end = 1;
}
#endif

static lv_obj_t *line(lv_point_precise_t *p, int ax2, int ay2, int bx2, int by2, int w, lv_area_t *a)
{
    p[0].x = px(ax2), p[0].y = px(ay2), p[1].x = px(bx2), p[1].y = px(by2);
    lv_obj_t *o = lv_line_create(lv_screen_active());
    lv_obj_remove_style_all(o);
    lv_obj_set_pos(o, 0, 0);
    lv_obj_set_size(o, W, H);
    lv_line_set_points(o, p, 2);
    lv_obj_set_style_line_width(o, w, 0);
    lv_obj_set_style_line_color(o, lv_color_hex(0xFFA500), 0);
    lv_obj_set_style_line_opa(o, LV_OPA_COVER, 0);
    lv_obj_set_style_line_rounded(o, false, 0);
    lv_obj_set_hidden(o, true);
#ifdef RAW_END
    lv_obj_set_send_draw_dsc_events(o, true);
    lv_obj_add_event_cb(o, raw_end, LV_EVENT_DRAW_DSC_BEGIN, NULL);
#endif
    int32_t x1 = LV_MIN(p[0].x, p[1].x) - w, x2 = LV_MAX(p[0].x, p[1].x) + w;
    int32_t y1 = LV_MIN(p[0].y, p[1].y) - w, y2 = LV_MAX(p[0].y, p[1].y) + w;
    if (x1 < a->x1)
        a->x1 = LV_MAX(x1, 0);
    if (y1 < a->y1)
        a->y1 = LV_MAX(y1, 0);
    if (x2 > a->x2)
        a->x2 = LV_MIN(x2, W - 1);
    if (y2 > a->y2)
        a->y2 = LV_MIN(y2, H - 1);
    return o;
}

#define PAINT 1536 /* words */
static uint32_t most;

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
    for (int k = 0; k < n; k++)
        lv_obj_set_hidden(o[k], !shown);
    render(a);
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

    for (int c = 0; c < 12; c++) {
        lv_area_t a = {W, H, -1, -1};
        lv_obj_t *o = line(pts[c], 241, 241, ENDS[c / 3][0], ENDS[c / 3][1], (int[]){2, 8, 16}[c % 3], &a);
        v[c] = best(&o, 1, &a, 1);
        v[14 + c] = best(&o, 1, &a, 0);
    }
    lv_obj_t *fan[24];
    lv_area_t a = {W, H, -1, -1};
    for (int k = 0; k < 24; k++)
        fan[k] = line(pts[12 + k], FAN[k][0], FAN[k][1], FAN[k][2], FAN[k][3], FAN[k][4], &a);
    v[13] = best(fan, 24, &a, 1);
    v[14 + 13] = best(fan, 24, &a, 0);
    v[30] = most;
    lv_mem_monitor_t m;
    lv_mem_monitor(&m);
    v[31] = m.total_size - m.free_biggest_size;
}

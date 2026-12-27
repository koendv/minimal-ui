// LVGL 9's rounded box (../rbox.c), or with -DLINE its line (../line.c),
// on the Sunton ESP32-2424S012 (ESP32-C3, 160 MHz): the bench of the
// Nucleo, the times by the CPU's cycle counter.
// LVGL from ~/src/lvgl as a library, the configuration ../conf/lv_conf.h.
#include <Arduino.h>
#include <esp_cpu.h>
#include <lvgl.h>

extern "C" uint32_t cycles(void)
{
    return esp_cpu_get_cycle_count();
}
extern "C" void bench_run(uint32_t *v);

static uint32_t v[32];

static const struct {
    int c;
    const char *name;
} CASES[] = {
#ifdef LINE
    {0, "0 deg, w 2"},  {1, "0 deg, w 8"},  {2, "0 deg, w 16"},  {3, "30 deg, w 2"}, {4, "30 deg, w 8"},
    {5, "30 deg, w 16"}, {6, "45 deg, w 2"}, {7, "45 deg, w 8"},  {8, "45 deg, w 16"}, {9, "70 deg, w 2"},
    {10, "70 deg, w 8"}, {11, "70 deg, w 16"}, {13, "fan of 24"},
};
#define HIDDEN 14
#else
    {0, "button r8"}, {2, "pill r16"}, {3, "panel r16"}, {5, "plain box"}, {8, "frame t2"}, {9, "frame t1"}, {10, "focus move"},
};
#define HIDDEN 11
#endif

void setup()
{
    // the backlight, GPIO3, at 50%
    ledcAttach(3, 5000, 8);
    ledcWrite(3, 128);
    Serial.begin(115200);
    delay(4000);
    bench_run(v);
    Serial.printf("lvgl: the render at most %u bytes of stack; heap in use about %u bytes\n", (unsigned)v[30], (unsigned)v[31]);
    for (auto &k : CASES) {
        uint32_t d = v[k.c] - v[HIDDEN + k.c];
        Serial.printf("lvgl: %-12s %8u cycles %5u.%02u us (shown %u, hidden %u)\n", k.name, (unsigned)d, (unsigned)(d / 160), (unsigned)(d % 160 * 100 / 160),
                      (unsigned)v[k.c], (unsigned)v[HIDDEN + k.c]);
    }
    Serial.println("lvgl: done");
}

void loop()
{
    delay(1000);
}

// The thick line of TFT_eSPI (~/src/TFT_eSPI): drawWideLine into a sprite
// in RAM, the background colour given, no pixel read back, the send left
// out: the comparison of step 2 of the port (CLUT-ENGINE-PLAN.md), the
// cases of ../../nucleo/line2_bench.c, the same coordinates (minimal-draw's
// doubled ones: a pixel centre 2x + 1 at x + 0.5, here x). Its ends round,
// a half width longer at each end than minimal-draw's square ones; float
// arithmetic. On the Sunton ESP32-2424S012 (ESP32-C3, 160 MHz) and the
// Nucleo-G0B1RE (64 MHz). Each case timed over N draws; the task's stack
// (the ESP32), its high-water mark before and after; the lit pixels of
// each case and their bounding box. Sprites of 16 and 8 bits a pixel.
// Then the same cases straight to the panel, RGB565, the drawing and the
// send together: on the Nucleo by TFT_eSPI's STM32 driver (-DSTM32), on
// the Sunton by its ESP32-C3 driver, built with the ESP32 core 2.0.17 and a
// copy of TFT_eSPI with SPI_PORT 2 (Processors/TFT_eSPI_ESP32_C3.h; the
// core's REG_SPI_BASE(1) is 0).
#include <SPI.h>
#include <TFT_eSPI.h>


TFT_eSPI tft;
TFT_eSprite spr(&tft);

static const int N = 20, ND = 5;
static const uint16_t FG = 0xFD20, BG = 0x0000;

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

/* a doubled coordinate to TFT_eSPI's: the centre of pixel x at x */
static float at(int d)
{
    return (d - 1) * 0.5f;
}

static void draw(TFT_eSPI &g, int c)
{
    if (c == 13) {
        for (int k = 0; k < 24; k++)
            g.drawWideLine(at(FAN[k][0]), at(FAN[k][1]), at(FAN[k][2]), at(FAN[k][3]), FAN[k][4], FG, BG);
        return;
    }
    static const int WIDTHS[3] = {2, 8, 16};
    g.drawWideLine(at(241), at(241), at(ENDS[c / 3][0]), at(ENDS[c / 3][1]), WIDTHS[c % 3], FG, BG);
}

static const char *NAMES[14] = {" 0 deg, w  2", " 0 deg, w  8", " 0 deg, w 16", "30 deg, w  2", "30 deg, w  8", "30 deg, w 16", "45 deg, w  2",
                                "45 deg, w  8", "45 deg, w 16", "70 deg, w  2", "70 deg, w  8", "70 deg, w 16", "", "fan of 24"};

static void run(int depth)
{
    spr.setColorDepth(depth);
    void *p = spr.createSprite(240, 240);
#ifdef ESP32
    Serial.printf("tft: sprite %d bpp, 240 x 240: %s, %u bytes free on the heap\n", depth, p ? "made" : "NOT MADE", (unsigned)ESP.getFreeHeap());
#else
    Serial.printf("tft: sprite %d bpp, 240 x 240: %s\n", depth, p ? "made" : "NOT MADE");
#endif
    if (!p)
        return;
    for (int c = 0; c < 14; c++) {
        if (!NAMES[c][0])
            continue;
        spr.fillSprite(BG);
#ifdef ESP32
        UBaseType_t before = uxTaskGetStackHighWaterMark(NULL);
        draw(spr, c);
        UBaseType_t after = uxTaskGetStackHighWaterMark(NULL);
        unsigned stack = (unsigned)(before - after) * (unsigned)sizeof(StackType_t);
#else
        draw(spr, c);
        unsigned stack = 0;
#endif
        // the shape: lit pixels, the bounding box
        int lit = 0, x0 = 999, y0 = 999, x1 = -1, y1 = -1;
        for (int y = 0; y < 240; y++)
            for (int x = 0; x < 240; x++) {
                uint16_t v = spr.readPixel(x, y);
                if (v != BG) {
                    lit++;
                    if (x < x0) x0 = x;
                    if (x > x1) x1 = x;
                    if (y < y0) y0 = y;
                    if (y > y1) y1 = y;
                }
            }
        spr.fillSprite(BG);
        uint32_t t0 = micros();
        for (int k = 0; k < N; k++)
            draw(spr, c);
        uint32_t t = micros() - t0;
        unsigned long h = (unsigned long)t * 100 / N;
        Serial.printf("tft: %d bpp %-12s %5lu.%02lu us, stack %u bytes, lit %d, box (%d, %d)..(%d, %d)\n", depth, NAMES[c], h / 100, h % 100,
                      stack, lit, x0, y0, x1, y1);
    }
    spr.deleteSprite();
}

/* the same cases straight to the panel, the background colour given (no
 * MISO on the panel: no pixel read back); the time the drawing and the
 * send together, the SPI blocking */
static void direct()
{
    for (int c = 0; c < 14; c++) {
        if (!NAMES[c][0])
            continue;
        tft.fillScreen(BG);
#ifdef ESP32
        UBaseType_t before = uxTaskGetStackHighWaterMark(NULL);
        draw(tft, c);
        UBaseType_t after = uxTaskGetStackHighWaterMark(NULL);
        unsigned stack = (unsigned)(before - after) * (unsigned)sizeof(StackType_t);
#else
        draw(tft, c);
        unsigned stack = 0;
#endif
        tft.fillScreen(BG);
        uint32_t t0 = micros();
        for (int k = 0; k < ND; k++)
            draw(tft, c);
        uint32_t t = micros() - t0;
        unsigned long h = (unsigned long)t * 100 / ND;
        Serial.printf("tft: panel %-12s %8lu.%02lu us, stack %u bytes\n", NAMES[c], h / 100, h % 100, stack);
    }
}

void setup()
{
#ifdef ESP32
    // the backlight, GPIO3, at 50%, as the Rust benches
#if ESP_ARDUINO_VERSION_MAJOR >= 3
    ledcAttach(3, 5000, 8);
    ledcWrite(3, 128);
#else
    ledcSetup(0, 5000, 8);
    ledcAttachPin(3, 0);
    ledcWrite(0, 128);
#endif
#else
    // the backlight, PA8, at 50%, as boards/stm32g0
    analogWrite(PA8, 128);
#endif
    Serial.begin(115200);
    delay(4000);
#ifdef ESP32
    Serial.printf("tft: TFT_eSPI %s, %u MHz\n", TFT_ESPI_VERSION, (unsigned)getCpuFrequencyMhz());
#else
    Serial.printf("tft: TFT_eSPI %s, %u MHz\n", TFT_ESPI_VERSION, (unsigned)(SystemCoreClock / 1000000));
#endif
    run(16);
    run(8);
#if defined(STM32)
    // TFT_eSPI's STM32 driver (-DSTM32, as its STM32 setups) writes SPI1's
    // registers itself; the core's SPI.begin() leaves SPI1 off while the
    // settings are its defaults: one transfer sets SPI1 up and enables it
    SPI.beginTransaction(SPISettings(SPI_FREQUENCY, MSBFIRST, SPI_MODE3));
    SPI.transfer(0);
    SPI.endTransaction();
#endif
    tft.init();
    tft.setRotation(0);
    direct();
    Serial.println("tft: done");
}

void loop()
{
    delay(1000);
}

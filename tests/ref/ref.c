/* SPDX-License-Identifier: MIT-0 */
/* Copyright (c) 2026 Koen De Vleeschauwer */

/*
  ref.c: the reference of phase 1, drawn by mui_2bpp itself (clut-dma,
  read only): the cluts of the two themes, a scene of text, controls,
  icons, boxes and bars in a full buffer, its tile map, and the bytes the
  stream function of mui_2bpp sends for it (u8x8_clut_stream_rgb444). The
  Rust tests (tests/reference.rs) draw the same scene and compare.

  The drawing is mui_2bpp's; the fonts are those of minimal-ui-fonts (the
  arguments), as the crate has them: the text font is the same bytes as
  mui_2bpp's, the controls and icons from the variable font of Material
  Symbols differ in a few pixels from mui_2bpp's instance.

  usage: ref DIR TEXT.bin CONTROLS.bin ICONS.bin
  Files in DIR: clut_light.bin, clut_dark.bin (16 entries of 2 words,
  little-endian), buffer.bin, map.bin, stream.bin, widths.txt.
*/

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "u8g2.h"
#include "u8x8_clut_driver.h"

static uint8_t font_text[65536], font_controls[8192], font_icons[8192];

static void load(const char *path, uint8_t *p, size_t n)
{
  FILE *f = fopen(path, "rb");

  if ( f == NULL || fread(p, 1, n, f) == 0 )
  {
    fprintf(stderr, "ref: %s\n", path);
    exit(1);
  }
  fclose(f);
}

static uint8_t buf[U8G2_BUF_SIZE];
static uint8_t map[U8G2_MAP_SIZE];
static uint32_t clut[16][2] __attribute__((aligned(128)));
static FILE *stream;

static uint8_t cad(u8x8_t *u8x8, uint8_t msg, uint8_t arg_int, void *arg_ptr)
{
  (void)u8x8;
  if ( msg == U8X8_MSG_CAD_SEND_DATA && stream != NULL )
    fwrite(arg_ptr, 1, arg_int, stream);
  return 1;
}

static uint8_t nothing(u8x8_t *u8x8, uint8_t msg, uint8_t arg_int, void *arg_ptr)
{
  (void)u8x8; (void)msg; (void)arg_int; (void)arg_ptr;
  return 1;
}

/* the themes of the clut-dma demo: light as menu_init() of mui_2bpp,
   dark as esp32/main/colors.c */
static void theme(u8g2_t *u8g2, int dark)
{
  if ( dark )
  {
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_STATUS, 0xE0E0E0, 0x303030);
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_TITLE, 0x90CAF9, 0x1E1E1E);
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_CONTENT, 0xE0E0E0, 0x121212);
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_BACK, 0xE0E0E0, 0x121212);
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_INVERTED, 0xFFFFFF, 0x2196F3);
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_EDIT, 0xFFFFFF, 0xF44336);
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_BUTTON, 0xFFFFFF, 0x1976D2);
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_INVERTED_CORNER, 0x2196F3, 0x121212);
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_EDIT_CORNER, 0xF44336, 0x121212);
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_BUTTON_CORNER, 0x1976D2, 0x121212);
    u8g2_SetRolePalette(u8g2, U8G2_ROLE_SLIDER, 0x121212, 0x424242, 0x424242, 0x2196F3);
  }
  else
  {
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_STATUS, 0x212121, 0xEEEEEE);
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_TITLE, 0x1565C0, 0xFFFFFF);
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_CONTENT, 0x212121, 0xF5F5F5);
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_BACK, 0x212121, 0xF5F5F5);
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_INVERTED, 0xFFFFFF, 0x2196F3);
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_EDIT, 0xFFFFFF, 0xF44336);
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_BUTTON, 0xFFFFFF, 0x1976D2);
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_INVERTED_CORNER, 0x2196F3, 0xF5F5F5);
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_EDIT_CORNER, 0xF44336, 0xF5F5F5);
    u8g2_SetRoleColor(u8g2, U8G2_ROLE_BUTTON_CORNER, 0x1976D2, 0xF5F5F5);
    u8g2_SetRolePalette(u8g2, U8G2_ROLE_SLIDER, 0xF5F5F5, 0xE0E0E0, 0xE0E0E0, 0x2196F3);
  }
}

static void dump(const char *dir, const char *name, const void *p, size_t n)
{
  char path[512];
  FILE *f;

  snprintf(path, sizeof path, "%s/%s", dir, name);
  f = fopen(path, "wb");
  fwrite(p, 1, n, f);
  fclose(f);
}

static void dump_clut(const char *dir, const char *name)
{
  uint8_t b[128];
  int i;

  for ( i = 0; i < 32; i++ )
  {
    uint32_t w = clut[i / 2][i % 2];
    b[4 * i] = (uint8_t)w; b[4 * i + 1] = (uint8_t)(w >> 8);
    b[4 * i + 2] = (uint8_t)(w >> 16); b[4 * i + 3] = (uint8_t)(w >> 24);
  }
  dump(dir, name, b, sizeof b);
}

/* the scene; tests/reference.rs draws the same */
static const char *const texts[] = { "Settings 设置", "Hello, World! 0123", "clip right", "left" };

static void scene(u8g2_t *u8g2)
{
  u8g2_SetFont(u8g2, font_text);
  u8g2_DrawUTF8(u8g2, 8, 40, texts[0]);
  u8g2_DrawUTF8(u8g2, 8, 72, texts[1]);
  u8g2_DrawUTF8(u8g2, 200, 104, texts[2]);
  u8g2_DrawUTF8(u8g2, (u8g2_uint_t)-6, 136, texts[3]);
  u8g2_SetControlFont(u8g2, font_controls);
  u8g2_DrawControl(u8g2, 8, 232, 28, 0xE835);
  u8g2_DrawControl(u8g2, 44, 232, 28, 0xE9DE);
  u8g2_DrawControl(u8g2, 80, 232, 28, 0xE836);
  u8g2_DrawControl(u8g2, 116, 232, 28, 0xE837);
  u8g2_SetFont(u8g2, font_icons);
  u8g2_DrawUTF8(u8g2, 28, 18, "\xee\xaf\x9f\xee\xaf\xa3");        /* U+EBDF U+EBE3 */
  u8g2_DrawUTF8(u8g2, 192, 18, "\xee\x86\xa5");                   /* U+E1A5 */
  u8g2_DrawBox(u8g2, 150, 200, 40, 10);
  u8g2_DrawFrame(u8g2, 150, 214, 40, 12);
  u8g2_MarkBar(u8g2, 16, 144, 104, 32, U8G2_ROLE_INVERTED);
  u8g2_MarkBar(u8g2, 144, 144, 80, 32, U8G2_ROLE_BUTTON);
}

int main(int argc, char **argv)
{
  u8g2_t u8g2;
  u8x8_t *u8x8 = u8g2_GetU8x8(&u8g2);
  const char *dir;
  char path[512];
  FILE *w;
  uint8_t r;
  unsigned i;

  if ( argc != 5 )
  {
    fprintf(stderr, "usage: ref DIR TEXT.bin CONTROLS.bin ICONS.bin\n");
    return 1;
  }
  dir = argv[1];
  load(argv[2], font_text, sizeof font_text);
  load(argv[3], font_controls, sizeof font_controls);
  load(argv[4], font_icons, sizeof font_icons);
  u8g2_SetupDisplay2bpp(&u8g2, buf, u8x8_d_st7789_240x280, cad, nothing, nothing);
  u8g2_SetupClut2bpp(&u8g2, map, clut);
  theme(&u8g2, 1);
  dump_clut(dir, "clut_dark.bin");
  theme(&u8g2, 0);
  dump_clut(dir, "clut_light.bin");

  u8g2_FirstPage(&u8g2);
  scene(&u8g2);
  dump(dir, "buffer.bin", buf, sizeof buf);
  dump(dir, "map.bin", map, sizeof map);

  snprintf(path, sizeof path, "%s/stream.bin", dir);
  stream = fopen(path, "wb");
  for ( r = 0; r < U8G2_TILE_ROWS; r++ )
    u8x8_clut_stream_rgb444(u8x8, buf + (unsigned)r * 8 * U8G2_LINE_STRIDE, U8G2_TILE_COLS,
        (uint16_t)(r * U8G2_TILE_COLS));
  fclose(stream);
  stream = NULL;

  snprintf(path, sizeof path, "%s/widths.txt", dir);
  w = fopen(path, "w");
  u8g2_SetFont(&u8g2, font_text);
  for ( i = 0; i < sizeof texts / sizeof texts[0]; i++ )
    fprintf(w, "%u %s\n", (unsigned)u8g2_GetUTF8Width(&u8g2, texts[i]), texts[i]);
  fclose(w);
  return 0;
}

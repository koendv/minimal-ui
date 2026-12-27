/* SPDX-License-Identifier: BSD-2-Clause */
/* Copyright (c) 2026 Koen De Vleeschauwer */

/*
  mui_2bpp_ref.c: the reference frames of rusty-u8g2's mui_2bpp module,
  drawn by mui_2bpp (clut-dma, read only), built with
  U8G2_DISPLAY_WIDTH 80, U8G2_DISPLAY_HEIGHT 64 and U8G2_PAGE_ROWS of the
  Makefile.

  usage: mui_2bpp_ref CASES.txt OUT.bin
  Each case of CASES.txt (src/case.rs) on a fresh screen: the operations
  on every page of the page loop. The display is a frame of the whole
  screen in the layout of the buffer (1280 bytes); OUT.bin gets a frame
  per case.
*/

#include "u8g2.h"
#include "common.h"

#define FRAME (U8G2_DISPLAY_HEIGHT * U8G2_LINE_STRIDE)

static const u8x8_display_info_t info =
{
  .tile_width = U8G2_TILE_COLS,
  .tile_height = U8G2_TILE_ROWS,
  .pixel_width = U8G2_DISPLAY_WIDTH,
  .pixel_height = U8G2_DISPLAY_HEIGHT,
};

static uint8_t frame[FRAME];
static uint8_t buf[U8G2_BUF_SIZE];

/* the display: a tile row, its 8 pixel rows U8G2_LINE_STRIDE apart, goes
   into the frame */
static uint8_t display_cb(u8x8_t *u8x8, uint8_t msg, uint8_t arg_int, void *arg_ptr)
{
  (void)arg_int;
  if ( msg == U8X8_MSG_DISPLAY_SETUP_MEMORY )
    u8x8_d_helper_display_setup_memory(u8x8, &info);
  if ( msg == U8X8_MSG_DISPLAY_DRAW_TILE )
  {
    u8x8_tile_t *t = (u8x8_tile_t *)arg_ptr;
    if ( t->x_pos != 0 || t->cnt != U8G2_TILE_COLS )
    {
      fprintf(stderr, "mui_2bpp_ref: a tile row in parts\n");
      exit(1);
    }
    memcpy(frame + t->y_pos * 8 * U8G2_LINE_STRIDE, t->tile_ptr, 8 * U8G2_LINE_STRIDE);
  }
  return 1;
}

static void run(u8g2_t *u8g2, char *line)
{
  op_t op;
  long *a = op.a;
  char *s = line;

  while ( next_op(&s, &op) )
  {
#define A(i) ((u8g2_uint_t)a[i])
    if ( strcmp(op.name, "level") == 0 ) u8g2_DrawPixelLevel(u8g2, A(0), A(1), (uint8_t)a[2]);
    else if ( strcmp(op.name, "line") == 0 ) u8g2_DrawLine(u8g2, A(0), A(1), A(2), A(3));
    else if ( strcmp(op.name, "circle") == 0 ) u8g2_DrawCircle(u8g2, A(0), A(1), A(2), (uint8_t)a[3]);
    else if ( strcmp(op.name, "disc") == 0 ) u8g2_DrawDisc(u8g2, A(0), A(1), A(2), (uint8_t)a[3]);
    else if ( strcmp(op.name, "box") == 0 ) u8g2_DrawBox(u8g2, A(0), A(1), A(2), A(3));
    else bad_op(&op);
#undef A
  }
}

int main(int argc, char **argv)
{
  char line[MAX_LINE], copy[MAX_LINE];
  FILE *in, *out;
  u8g2_t u8g2;

  if ( argc != 3 )
  {
    fprintf(stderr, "usage: mui_2bpp_ref CASES.txt OUT.bin\n");
    return 2;
  }
  in = fopen(argv[1], "r");
  out = fopen(argv[2], "wb");
  if ( in == NULL || out == NULL )
  {
    fprintf(stderr, "mui_2bpp_ref: %s, %s\n", argv[1], argv[2]);
    return 1;
  }
  while ( fgets(line, sizeof line, in) != NULL )
  {
    memset(frame, 0, sizeof frame);
    u8g2_SetupDisplay2bpp(&u8g2, buf, display_cb, u8x8_dummy_cb, u8x8_dummy_cb, u8x8_dummy_cb);
    u8g2_FirstPage(&u8g2);
    do
    {
      strcpy(copy, line);
      run(&u8g2, copy);
    } while ( u8g2_NextPage(&u8g2) );
    fwrite(frame, 1, sizeof frame, out);
  }
  fclose(out);
  fclose(in);
  return 0;
}

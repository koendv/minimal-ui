/* SPDX-License-Identifier: BSD-2-Clause */
/* Copyright (c) 2026 Koen De Vleeschauwer */

/*
  u8g2_ref.c: the reference frames of rusty-u8g2's u8g2 module, drawn by
  plain u8g2 (commit d6c8499c, extracted into build/ by the Makefile).

  usage: u8g2_ref CASES.txt PAGE_ROWS OUT.bin
  Each case of CASES.txt (src/case.rs) on a fresh screen of 80 x 64
  pixels, with a page buffer of PAGE_ROWS tile rows, U8G2_R0, the layout
  u8g2_ll_hvline_vertical_top_lsb: the operations on every page of the
  page loop. The display is a frame of the whole screen in the layout of
  the buffer (640 bytes); OUT.bin gets a frame per case.
*/

#include "u8g2.h"
#include "common.h"

#define WIDTH 80
#define HEIGHT 64
#define FRAME (WIDTH * HEIGHT / 8)

static const u8x8_display_info_t info =
{
  .tile_width = WIDTH / 8,
  .tile_height = HEIGHT / 8,
  .pixel_width = WIDTH,
  .pixel_height = HEIGHT,
};

static uint8_t frame[FRAME];
static uint8_t buf[FRAME];

/* the display: the tiles go into the frame */
static uint8_t display_cb(u8x8_t *u8x8, uint8_t msg, uint8_t arg_int, void *arg_ptr)
{
  (void)arg_int;
  if ( msg == U8X8_MSG_DISPLAY_SETUP_MEMORY )
    u8x8_d_helper_display_setup_memory(u8x8, &info);
  if ( msg == U8X8_MSG_DISPLAY_DRAW_TILE )
  {
    u8x8_tile_t *t = (u8x8_tile_t *)arg_ptr;
    memcpy(frame + t->y_pos * WIDTH + t->x_pos * 8, t->tile_ptr, t->cnt * 8);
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
    if ( strcmp(op.name, "color") == 0 ) u8g2_SetDrawColor(u8g2, (uint8_t)a[0]);
    else if ( strcmp(op.name, "clip") == 0 ) u8g2_SetClipWindow(u8g2, A(0), A(1), A(2), A(3));
    else if ( strcmp(op.name, "maxclip") == 0 ) u8g2_SetMaxClipWindow(u8g2);
    else if ( strcmp(op.name, "pixel") == 0 ) u8g2_DrawPixel(u8g2, A(0), A(1));
    else if ( strcmp(op.name, "hvline") == 0 ) u8g2_DrawHVLine(u8g2, A(0), A(1), A(2), (uint8_t)a[3]);
    else if ( strcmp(op.name, "line") == 0 ) u8g2_DrawLine(u8g2, A(0), A(1), A(2), A(3));
    else if ( strcmp(op.name, "circle") == 0 ) u8g2_DrawCircle(u8g2, A(0), A(1), A(2), (uint8_t)a[3]);
    else if ( strcmp(op.name, "disc") == 0 ) u8g2_DrawDisc(u8g2, A(0), A(1), A(2), (uint8_t)a[3]);
    else if ( strcmp(op.name, "ellipse") == 0 ) u8g2_DrawEllipse(u8g2, A(0), A(1), A(2), A(3), (uint8_t)a[4]);
    else if ( strcmp(op.name, "fellipse") == 0 ) u8g2_DrawFilledEllipse(u8g2, A(0), A(1), A(2), A(3), (uint8_t)a[4]);
    else if ( strcmp(op.name, "box") == 0 ) u8g2_DrawBox(u8g2, A(0), A(1), A(2), A(3));
    else if ( strcmp(op.name, "frame") == 0 ) u8g2_DrawFrame(u8g2, A(0), A(1), A(2), A(3));
    else if ( strcmp(op.name, "rbox") == 0 ) u8g2_DrawRBox(u8g2, A(0), A(1), A(2), A(3), A(4));
    else if ( strcmp(op.name, "rframe") == 0 ) u8g2_DrawRFrame(u8g2, A(0), A(1), A(2), A(3), A(4));
    else if ( strcmp(op.name, "arc") == 0 ) u8g2_DrawArc(u8g2, A(0), A(1), A(2), (uint8_t)a[3], (uint8_t)a[4]);
    else bad_op(&op);
#undef A
  }
}

int main(int argc, char **argv)
{
  char line[MAX_LINE], copy[MAX_LINE];
  FILE *in, *out;
  int rows;
  u8g2_t u8g2;

  if ( argc != 4 )
  {
    fprintf(stderr, "usage: u8g2_ref CASES.txt PAGE_ROWS OUT.bin\n");
    return 2;
  }
  in = fopen(argv[1], "r");
  rows = atoi(argv[2]);
  out = fopen(argv[3], "wb");
  if ( in == NULL || out == NULL || rows < 1 || rows > HEIGHT / 8 )
  {
    fprintf(stderr, "u8g2_ref: %s, %s, %s\n", argv[1], argv[2], argv[3]);
    return 1;
  }
  while ( fgets(line, sizeof line, in) != NULL )
  {
    memset(frame, 0, sizeof frame);
    u8x8_Setup(u8g2_GetU8x8(&u8g2), display_cb, u8x8_dummy_cb, u8x8_dummy_cb, u8x8_dummy_cb);
    u8g2_SetupBuffer(&u8g2, buf, (uint8_t)rows, u8g2_ll_hvline_vertical_top_lsb, U8G2_R0);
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

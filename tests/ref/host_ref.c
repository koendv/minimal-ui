/* SPDX-License-Identifier: MIT-0 */
/* Copyright (c) 2026 Koen De Vleeschauwer */

/*
  host_ref.c: the host of mui_2bpp (demo/host.h) for the references: the
  bytes to the ST7789 go to a model of its RAM (240 x 320, RGB444), as
  minimal-ui's sim does; at the end of a frame (host_frame()) the screen,
  240 x 240 from RAM row 20 (the 240x280 panel), RGB444 2 pixels in 3
  bytes, to FRAMES.bin, and the tile rows written to FRAMES.bin.rows.
*/

#include <stdio.h>
#include <stdlib.h>
#include "host.h"

#define RAM_W 240
#define RAM_H 320
#define Y_OFFSET 20

static uint16_t ram[RAM_W * RAM_H];
static FILE *frames, *rows;
static int dc, cmd, nargs, writing, npend, ramwr;
static uint8_t args[4], pend[3];
static int xs, xe = RAM_W - 1, ys, ye = RAM_H - 1, x, y;
static int row_lo = 1 << 30, row_hi = -1;

void host_open(const char *path)
{
  char p[512];

  frames = fopen(path, "wb");
  snprintf(p, sizeof p, "%s.rows", path);
  rows = fopen(p, "w");
  if ( frames == NULL || rows == NULL )
  {
    perror(path);
    exit(1);
  }
}

void host_close(void)
{
  fclose(frames);
  fclose(rows);
}

static void pixel(uint16_t c)
{
  if ( x < RAM_W && y < RAM_H )
  {
    ram[y * RAM_W + x] = c;
    if ( y < row_lo ) row_lo = y;
    if ( y > row_hi ) row_hi = y;
  }
  if ( ++x > xe )
  {
    x = xs;
    if ( ++y > ye )
      y = ys;
  }
}

static void byte(uint8_t b)
{
  if ( !dc )
  {
    cmd = b;
    nargs = 0;
    npend = 0;
    writing = b == 0x2C;
    if ( writing )
    {
      ramwr++;
      x = xs;
      y = ys;
    }
    return;
  }
  if ( writing )
  {
    pend[npend++] = b;
    if ( npend == 3 )
    {
      pixel((uint16_t)(pend[0] << 4 | pend[1] >> 4));
      pixel((uint16_t)((pend[1] & 0x0F) << 8 | pend[2]));
      npend = 0;
    }
    return;
  }
  if ( nargs < 4 )
    args[nargs++] = b;
  if ( nargs == 4 )
  {
    int lo = args[0] << 8 | args[1], hi = args[2] << 8 | args[3];
    if ( cmd == 0x2A ) { xs = lo; xe = hi; }
    if ( cmd == 0x2B ) { ys = lo; ye = hi; }
  }
}

unsigned host_frame(void)
{
  unsigned n = (unsigned)ramwr;
  int i, j;

  for ( i = Y_OFFSET; i < Y_OFFSET + 240; i++ )
    for ( j = 0; j < RAM_W; j += 2 )
    {
      uint16_t c0 = ram[i * RAM_W + j], c1 = ram[i * RAM_W + j + 1];
      fputc(c0 >> 4, frames);
      fputc((c0 & 0x0F) << 4 | c1 >> 8, frames);
      fputc(c1 & 0xFF, frames);
    }
  if ( row_hi < 0 )
    fprintf(rows, "-1 -1\n");
  else
    fprintf(rows, "%d %d\n", (row_lo - Y_OFFSET) / 8, (row_hi - Y_OFFSET) / 8);
  row_lo = 1 << 30;
  row_hi = -1;
  ramwr = 0;
  return n;
}

uint8_t host_byte_cb(u8x8_t *u8x8, uint8_t msg, uint8_t arg_int, void *arg_ptr)
{
  uint8_t *data = (uint8_t *)arg_ptr;

  (void)u8x8;
  if ( msg == U8X8_MSG_BYTE_SEND )
    while ( arg_int-- > 0 )
      byte(*data++);
  else if ( msg == U8X8_MSG_BYTE_SET_DC )
    dc = arg_int;
  return 1;
}

uint8_t host_gpio_and_delay_cb(u8x8_t *u8x8, uint8_t msg, uint8_t arg_int, void *arg_ptr)
{
  (void)u8x8; (void)msg; (void)arg_int; (void)arg_ptr;
  return 1;
}

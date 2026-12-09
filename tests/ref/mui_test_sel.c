/* SPDX-License-Identifier: MIT-0 */
/* Copyright (c) 2026 Koen De Vleeschauwer */

/*
  mui_test_sel.c: the forms and fields of mui_test.c of mui_2bpp (included,
  read only), with the keys of mui_test, for some forms, each field from
  fresh variables: so the frames of a field do not depend on the fields
  before it, and the two builds of minimal-ui (the edit modes) can each be
  compared on their own fields.

  usage: mui_test_sel FRAMES.bin NAMES.txt FORM...
*/

#include <stdlib.h>
#define main mui_test_main
#include "mui_test.c"
#undef main

static void reset(void)
{
  unsigned i;

  for ( i = 0; i < 4; i++ )
  {
    n_u8[i] = 7;
    n_x8[i] = 0x2A;
    n_s8[i] = -1;
    opt[i] = 0;
  }
  for ( i = 0; i < 8; i++ )
    bar[i] = 30;
  chr = 'A';
  chk = 0;
  radio = 0;
  list_line[0] = list_line[1] = 0;
  list_sel = goto_sel = 0;
  parent[0] = parent[1] = parent[2] = 0;
  exit_value = 0;
  other = 0;
}

int main(int argc, char **argv)
{
  int a;
  unsigned k, n;
  const char *p;

  if ( argc < 4 )
  {
    fprintf(stderr, "usage: mui_test_sel FRAMES.bin NAMES.txt FORM...\n");
    return 1;
  }
  host_open(argv[1]);
  names = fopen(argv[2], "w");
  u8g2_Setup_st7789_240x280(&u8g2, buf, host_byte_cb, host_gpio_and_delay_cb);
  u8g2_InitDisplay(&u8g2);
  u8g2_SetFlipMode(&u8g2, 1);
  u8g2_SetupClut2bpp(&u8g2, map, clut);
  u8g2_SetRoleColor(&u8g2, U8G2_ROLE_STATUS, 0x212121, 0xEEEEEE);
  u8g2_SetRoleColor(&u8g2, U8G2_ROLE_TITLE, 0x1565C0, 0xFFFFFF);
  u8g2_SetRoleColor(&u8g2, U8G2_ROLE_CONTENT, 0x212121, 0xF5F5F5);
  u8g2_SetRoleColor(&u8g2, U8G2_ROLE_BACK, 0x212121, 0xF5F5F5);
  u8g2_SetRoleColor(&u8g2, U8G2_ROLE_INVERTED, 0xFFFFFF, 0x2196F3);
  u8g2_SetRoleColor(&u8g2, U8G2_ROLE_EDIT, 0xFFFFFF, 0xF44336);
  u8g2_SetRoleColor(&u8g2, U8G2_ROLE_BUTTON, 0xFFFFFF, 0x1976D2);
  u8g2_SetRoleColor(&u8g2, U8G2_ROLE_INVERTED_CORNER, 0x2196F3, 0xF5F5F5);
  u8g2_SetRoleColor(&u8g2, U8G2_ROLE_EDIT_CORNER, 0xF44336, 0xF5F5F5);
  u8g2_SetRoleColor(&u8g2, U8G2_ROLE_BUTTON_CORNER, 0x1976D2, 0xF5F5F5);
  u8g2_SetRolePalette(&u8g2, U8G2_ROLE_SLIDER, 0xF5F5F5, 0xE0E0E0, 0xE0E0E0, 0x2196F3);
  u8g2_SetControlFont(&u8g2, font_controls_28);
  mui_Init(&mui, &u8g2, fds, muif_list, sizeof muif_list / sizeof muif_list[0]);

  for ( a = 3; a < argc; a++ )
  {
    unsigned form = (unsigned)atoi(argv[a]);

    reset();
    go(form, 0);
    for ( p = form_keys; *p; p++ )
      key(form, 0, *p);
    mui_GotoForm(&mui, (uint8_t)form, 0);
    mui_PrevField(&mui);
    n = mui_GetCurrentCursorFocusPosition(&mui) + 1u;
    for ( k = 0; k < n; k++ )
    {
      reset();
      go(form, k);
      for ( p = field_keys; *p; p++ )
        key(form, k, *p);
    }
  }
  fclose(names);
  host_close();
  return 0;
}

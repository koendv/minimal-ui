/* SPDX-License-Identifier: BSD-2-Clause */
/* Copyright (c) 2026 Koen De Vleeschauwer */

/*
  common.h: the reading of the cases, for u8g2_ref.c and mui_2bpp_ref.c.
  A case is a line of operations separated by ';', each a name and up to
  6 numbers (src/case.rs). A number below 0 is passed as u8g2_uint_t:
  wrapped to 16 bits.
*/

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define MAX_LINE 1024

typedef struct
{
  char name[16];
  int n;
  long a[6];
} op_t;

/* the next operation of the line at *s; 0 at the end */
static int next_op(char **s, op_t *op)
{
  char *p = *s, *end;
  int used;

  while ( *p == ' ' || *p == ';' )
    p++;
  if ( *p == '\0' || *p == '\n' )
    return 0;
  end = strchr(p, ';');
  if ( end != NULL )
    *end = '\0';
  op->n = sscanf(p, "%15s %ld %ld %ld %ld %ld %ld%n", op->name, &op->a[0], &op->a[1], &op->a[2],
      &op->a[3], &op->a[4], &op->a[5], &used) - 1;
  *s = end != NULL ? end + 1 : p + strlen(p);
  return 1;
}

static void bad_op(const op_t *op)
{
  fprintf(stderr, "no operation %s\n", op->name);
  exit(2);
}

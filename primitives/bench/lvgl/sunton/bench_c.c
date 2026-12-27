/* ../rbox.c, or with -DLINE ../line.c, compiled in the sketch */
#define BENCH_KHZ 160000
#ifdef LINE
#include "line.c"
#else
#include "rbox.c"
#endif

#include <stdint.h>

/* the system clock's cycles: TIM2 on the board, a counter on the PC */
uint32_t cycles(void);

/* the bench: results into v[0..31] */
void bench_run(uint32_t *v);

#ifdef PROF
extern volatile int prof_on;
void prof_start(void);
#define PROF_ON(on) (prof_on = (on))
#else
#define PROF_ON(on) ((void)0)
#endif

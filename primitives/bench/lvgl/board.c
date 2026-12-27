/*
 * The Nucleo-G0B1RE: 64 MHz from HSI16 by the PLL (M 1, N 8, R 2), as
 * boards/stm32g0; flash at 2 wait states, prefetch and cache on. TIM2, 32
 * bits, counts the system clock, and stops while the probe halts the core. The stack painted, its peak measured. The
 * results in `bench`, read by the probe.
 */
#include <stdint.h>
#include <string.h>

#include "bench.h"

#define REG(a) (*(volatile uint32_t *)(a))
#define RCC 0x40021000u
#define FLASH_ACR REG(0x40022000u)
#define TIM2 0x40000000u

struct {
    uint32_t magic, done, sysclk, stack;
    uint32_t v[32];
} bench;

extern uint32_t _sidata, _sdata, _edata, _sbss, _ebss, _estack;

uint32_t cycles(void)
{
    return REG(TIM2 + 0x24);
}

static void clock64(void)
{
    FLASH_ACR = (FLASH_ACR & ~7u) | 2u | (1u << 8) | (1u << 9);
    while ((FLASH_ACR & 7u) != 2u) {
    }
    REG(RCC + 0x0C) = (1u << 29) | (1u << 28) | (8u << 8) | (0u << 4) | 2u; /* R 2, REN, N 8, M 1, HSI16 */
    REG(RCC + 0x00) |= 1u << 24;
    while (!(REG(RCC + 0x00) & (1u << 25))) {
    }
    REG(RCC + 0x08) = (REG(RCC + 0x08) & ~7u) | 2u;
    while (((REG(RCC + 0x08) >> 3) & 7u) != 2u) {
    }
    REG(RCC + 0x3C) |= 1u | (1u << 27); /* TIM2, DBGMCU */
    REG(0x40015808u) |= 1u;             /* DBG_TIM2_STOP: TIM2 halts with the core, as the probe reads */
    REG(TIM2 + 0x28) = 0;
    REG(TIM2 + 0x2C) = 0xFFFFFFFFu;
    REG(TIM2 + 0x14) = 1;
    REG(TIM2 + 0x00) = 1;
}

int main(void)
{
    clock64();
    uint32_t sp;
    __asm volatile("mov %0, sp" : "=r"(sp));
    for (uint32_t *p = &_ebss; p < (uint32_t *)(sp - 64); p++)
        *p = 0xA5A5A5A5u;
    bench.magic = 0xBE4C0001u;
    bench.sysclk = 64000000u;
    bench_run(bench.v);
    uint32_t *p = &_ebss;
    while (*p == 0xA5A5A5A5u)
        p++;
    bench.stack = (uint32_t)&_estack - (uint32_t)p;
    bench.done = 1;
    for (;;) {
    }
}

void Reset_Handler(void)
{
    uint32_t *s = &_sidata, *d = &_sdata;
    while (d < &_edata)
        *d++ = *s++;
    for (d = &_sbss; d < &_ebss;)
        *d++ = 0;
    main();
}

#ifdef PROF
/* The profile: SysTick every 6400 cycles (100 us) takes the PC of the
 * interrupted code from the exception frame, while prof_on. */
#define PROF_N 8192
uint32_t prof[PROF_N];
uint32_t prof_n;
volatile int prof_on;

void systick_c(const uint32_t *frame)
{
    if (prof_on && prof_n < PROF_N)
        prof[prof_n++] = frame[6];
}

__attribute__((naked)) void SysTick_Handler(void)
{
    __asm volatile("mov r0, sp\n ldr r1, =systick_c\n bx r1\n");
}

void prof_start(void)
{
    REG(0xE000E014u) = 6400 - 1; /* SYST_RVR */
    REG(0xE000E018u) = 0;        /* SYST_CVR */
    REG(0xE000E010u) = 7;        /* the core clock, the interrupt, on */
}
#define SYSTICK SysTick_Handler
#else
#define SYSTICK 0
#endif

__attribute__((section(".isr_vector"), used)) const void *vectors[16] = {
    &_estack, Reset_Handler, [15] = (const void *)SYSTICK};

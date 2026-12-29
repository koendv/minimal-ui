/* Byte, halfword and word stores by the core over SIZE bytes at TEST, each
   read back at once, and the whole region again after the pass, against
   values computed from the address and a seed.
   TEST, SIZE, RESULTS: see build.sh. With -DHOST: the same test on a PC. */
typedef unsigned int u32; typedef unsigned short u16; typedef unsigned char u8;
#define PER_PASS 16   /* errors recorded of each kind of pass, over all seeds */
struct res {
    u32 magic;        /* 0x600dd00e: the test ended */
    u32 seeds;        /* seeds done, 6 */
    u32 bad;          /* wrong reads */
    u32 same;         /* of these, a second read gave the same wrong value */
    u32 once[7];      /* wrong reads right after the store, by pass */
    u32 later[7];     /* wrong bytes after the pass, by pass */
    u32 lost, gained; /* wrong bits: 1 read as 0, 0 read as 1 */
    u32 cycles;       /* mcycle of the whole test */
    u32 nrec;
    u32 rec[7 * PER_PASS][4]; /* seed << 4 | pass, 0x100 if after the pass; address; got; want */
};
#ifdef HOST
#include <stdio.h>
static struct res R0; static u32 MEM[SIZE / 4];
#define RES ((volatile struct res *)&R0)
#define BASE MEM
#define TEST 0u
static u32 cyc(void) { return 0; }
#else
#define RES ((volatile struct res *)RESULTS)
#define BASE TEST
static u32 cyc(void) { u32 c; __asm__ volatile ("csrr %0, mcycle" : "=r"(c)); return c; }
#endif
#define N ((u32)SIZE)
#define B ((volatile u8 *)BASE)
#define H ((volatile u16 *)BASE)
#define W ((volatile u32 *)BASE)

static u32 val(u32 seed, u32 a) {
    u32 x = a * 2654435761u ^ seed;
    x ^= x >> 15; x *= 2246822519u; x ^= x >> 13; return x;
}
static u32 ones(u32 x) { u32 n = 0; for (; x; x &= x - 1) n++; return n; }

static void bad(u32 p, u32 a, u32 got, u32 want, u32 again) {
    u32 k = p & 15, seen = RES->once[k] + RES->later[k], n = RES->nrec;
    if (seen < PER_PASS) {
        RES->rec[n][0] = p; RES->rec[n][1] = TEST + a;
        RES->rec[n][2] = got; RES->rec[n][3] = want;
        RES->nrec = n + 1;
    }
    if (p & 0x100) RES->later[k]++; else RES->once[k]++;
    RES->bad++;
    if (again == got) RES->same++;
    RES->lost += ones(want & ~got);
    RES->gained += ones(got & ~want);
}
/* a store, and its read at once */
static void sb(u32 p, u32 a, u32 v) { v &= 0xff; B[a] = v; u32 g = B[a]; if (g != v) bad(p, a, g, v, B[a]); }
static void sh(u32 p, u32 a, u32 v) { v &= 0xffff; H[a / 2] = v; u32 g = H[a / 2]; if (g != v) bad(p, a, g, v, H[a / 2]); }
static void sw(u32 p, u32 a, u32 v) { W[a / 4] = v; u32 g = W[a / 4]; if (g != v) bad(p, a, g, v, W[a / 4]); }
/* a byte after the pass */
static void check(u32 p, u32 a, u32 want) { u32 g = B[a]; if (g != want) bad(p | 0x100, a, g, want, B[a]); }
/* the region after a pass of stores of size bytes */
static void verify(u32 p, u32 seed, u32 size) {
    for (u32 a = 0; a < N; a++)
        check(p, a, (val(seed, a & ~(size - 1)) >> (8 * (a & (size - 1)))) & 0xff);
}
/* the nibble pass: the byte a, with one nibble changed */
static u32 nibble(u32 seed, u32 a, u32 o) {
    u32 nib = val(seed + 15, a) & 15;
    return val(seed + 14, a) & 1 ? (o & 0x0f) | (nib << 4) : (o & 0xf0) | nib;
}

int main(void) {
    u32 t0 = cyc();
    for (u32 i = 0; i < sizeof(struct res) / 4; i++) ((volatile u32 *)RES)[i] = 0;
    for (u32 s = 1; s <= 6; s++) {
        u32 p = s << 4;
        for (u32 a = 0; a < N; a++) sb(p | 0, a, val(s, a));                      /* 0: bytes, ascending */
        verify(p | 0, s, 1);
        for (u32 a = N; a > 0;) { a--; sb(p | 1, a, val(s + 99, a)); }            /* 1: bytes, descending */
        verify(p | 1, s + 99, 1);
        for (u32 a = 0; a < N; a += 2) sh(p | 2, a, val(s + 7, a));               /* 2: halfwords, ascending */
        verify(p | 2, s + 7, 2);
        for (u32 a = N; a > 0;) { a -= 2; sh(p | 3, a, val(s + 8, a)); }          /* 3: halfwords, descending */
        verify(p | 3, s + 8, 2);
        for (u32 a = 0; a < N; a += 4) sw(p | 4, a, val(s + 11, a));              /* 4: words, ascending */
        verify(p | 4, s + 11, 4);
        for (u32 a = N; a > 0;) { a -= 4; sw(p | 5, a, val(s + 12, a)); }         /* 5: words, descending */
        verify(p | 5, s + 12, 4);
        for (u32 a = 0; a < N; a += 4) W[a / 4] = val(s + 13, a);                 /* 6: words, then a nibble */
        for (u32 a = 0; a < N; a++) sb(p | 6, a, nibble(s, a, B[a]));             /*    of each byte, ascending */
        for (u32 a = 0; a < N; a++)
            check(p | 6, a, nibble(s, a, (val(s + 13, a & ~3u) >> (8 * (a & 3))) & 0xff));
        RES->seeds = s;
    }
    RES->cycles = cyc() - t0;
    RES->magic = 0x600dd00e;
#ifdef HOST
    printf("seeds %u, wrong reads %u\n", R0.seeds, R0.bad);
    return R0.seeds != 6 || R0.bad != 0;
#else
    for (;;) {}
#endif
}

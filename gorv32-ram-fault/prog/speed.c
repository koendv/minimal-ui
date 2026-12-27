/* cycles for 4096 word stores, 4096 word loads, 16384 byte stores, 16384
   byte loads, on the region at TEST */
typedef unsigned int u32; typedef unsigned char u8;
static inline u32 cyc(void) { u32 c; __asm__ volatile ("csrr %0, mcycle" : "=r"(c)); return c; }
int main(void) {
    volatile u32 *r = (volatile u32 *)RESULTS; volatile u32 *w = (volatile u32 *)TEST; volatile u8 *b = (volatile u8 *)TEST;
    u32 t, s = 0;
    t = cyc(); for (u32 i = 0; i < 4096; i++) w[i] = i; r[1] = cyc() - t;
    t = cyc(); for (u32 i = 0; i < 4096; i++) s += w[i]; r[2] = cyc() - t;
    t = cyc(); for (u32 i = 0; i < 16384; i++) b[i] = (u8)i; r[3] = cyc() - t;
    t = cyc(); for (u32 i = 0; i < 16384; i++) s += b[i]; r[4] = cyc() - t;
    t = cyc(); for (u32 i = 0; i < 4096; i++) { } r[5] = cyc() - t;
    r[6] = s; r[0] = 0x5eed5eed;
    for (;;) {}
}

/* Byte, halfword and word stores by the core over a 32 KiB region of the
   GoRV32's On-Chip RAM, each read back at once and after the pass, against
   values computed from the address and a seed. */
typedef unsigned int u32; typedef unsigned short u16; typedef unsigned char u8;
#define N 0x4000u
struct res { u32 magic, passes, bad, nrec; u32 rec[96][4]; };  /* pass, addr, got, want */
#define RES ((volatile struct res *)RESULTS)
static volatile u8 *const B = (volatile u8 *)TEST;
static volatile u16 *const H = (volatile u16 *)TEST;
static volatile u32 *const W = (volatile u32 *)TEST;
static u32 val(u32 seed, u32 a) { u32 x = a * 2654435761u ^ seed; x ^= x >> 15; x *= 2246822519u; x ^= x >> 13; return x; }
static void bad(u32 pass, u32 a, u32 got, u32 want) {
    u32 n = RES->nrec;
    if (n < 96) { RES->rec[n][0] = pass; RES->rec[n][1] = TEST + a; RES->rec[n][2] = got; RES->rec[n][3] = want; RES->nrec = n + 1; }
    RES->bad = RES->bad + 1;
}
/* the region against the byte values the pass left: v(a) */
static void verify(u32 pass, u32 seed, int kind) {
    for (u32 a = 0; a < N; a++) {
        u32 want = kind == 0 ? val(seed, a) & 0xff
                 : kind == 1 ? (val(seed, a & ~1u) >> (8 * (a & 1))) & 0xff
                 : (val(seed, a & ~3u) >> (8 * (a & 3))) & 0xff;
        if (B[a] != want) bad(pass | 0x100, a, B[a], want);
    }
}
static inline u32 cyc(void) { u32 c; __asm__ volatile ("csrr %0, mcycle" : "=r"(c)); return c; }
int main(void) {
    u32 t0 = cyc();
    RES->magic = 0; RES->passes = 0; RES->bad = 0; RES->nrec = 0;
    for (u32 seed = 1; seed <= 6; seed++) {
        u32 p = seed << 4;
        /* 0: bytes ascending, 1: bytes descending */
        for (u32 a = 0; a < N; a++) { u8 v = val(seed, a); B[a] = v; if (B[a] != v) bad(p | 0, a, B[a], v); }
        verify(p | 0, seed, 0);
        for (u32 i = N; i-- > 0;) { u8 v = val(seed + 99, i); B[i] = v; if (B[i] != v) bad(p | 1, i, B[i], v); }
        verify(p | 1, seed + 99, 0);
        /* 2, 3: halfwords ascending, descending */
        for (u32 a = 0; a < N; a += 2) { u16 v = val(seed + 7, a); H[a / 2] = v; if (H[a / 2] != v) bad(p | 2, a, H[a / 2], v); }
        verify(p | 2, seed + 7, 1);
        for (u32 a = N; a > 0;) { a -= 2; u16 v = val(seed + 8, a); H[a / 2] = v; if (H[a / 2] != v) bad(p | 3, a, H[a / 2], v); }
        verify(p | 3, seed + 8, 1);
        /* 4, 5: words ascending, descending */
        for (u32 a = 0; a < N; a += 4) { u32 v = val(seed + 11, a); W[a / 4] = v; if (W[a / 4] != v) bad(p | 4, a, W[a / 4], v); }
        verify(p | 4, seed + 11, 2);
        for (u32 a = N; a > 0;) { a -= 4; u32 v = val(seed + 12, a); W[a / 4] = v; if (W[a / 4] != v) bad(p | 5, a, W[a / 4], v); }
        verify(p | 5, seed + 12, 2);
        /* 6: words, then the strip's nibbles: read a byte, set one nibble, store */
        for (u32 a = 0; a < N; a += 4) W[a / 4] = val(seed + 13, a);
        for (u32 a = 0; a < N; a++) {
            u32 hi = val(seed + 14, a) & 1, nib = val(seed + 15, a) & 15;
            u8 o = B[a]; u8 v = hi ? (u8)((o & 0x0f) | (nib << 4)) : (u8)((o & 0xf0) | nib);
            B[a] = v; if (B[a] != v) bad(p | 6, a, B[a], v);
        }
        for (u32 a = 0; a < N; a++) {
            u8 o = (val(seed + 13, a & ~3u) >> (8 * (a & 3))) & 0xff;
            u32 hi = val(seed + 14, a) & 1, nib = val(seed + 15, a) & 15;
            u8 want = hi ? (u8)((o & 0x0f) | (nib << 4)) : (u8)((o & 0xf0) | nib);
            if (B[a] != want) bad(p | 0x106, a, B[a], want);
        }
        RES->passes = RES->passes + 1;
    }
    ((volatile u32 *)RESULTS)[388] = cyc() - t0;
    RES->magic = 0x600dd00e;
    for (;;) {}
}

/* The smallest loops that show the fault: word stores over 16 KiB at TEST,
   with 0 to 15 nops in the loop; the region is checked after the loop. The
   store is a 2-byte instruction, halfway a word of the program or at the start
   of one: the program runs from the On-Chip RAM too.
   TEST, RESULTS: see build.sh. */
typedef unsigned int u32;
#define N 0x4000u
#define K 2654435761u
#define SEEDS 6
struct res {
    u32 magic;             /* 0x5eeb0000: the test ended */
    u32 stored;            /* words stored in a case */
    u32 wrong, bit2;       /* wrong words, of these with address bit 2 set */
    u32 lost, gained;      /* wrong bits: 1 read as 0, 0 read as 1 */
    u32 next0;             /* of the lost bits: the word stored next has a 0 there */
    u32 cycles;
    u32 count[8][16];      /* wrong words, by loop and nops */
};
#define RES ((volatile struct res *)RESULTS)

/* the word stored at p is p * K ^ seed */
#define LOOP(n, start, store, next) do { \
    register u32 v __asm__("a4"), w __asm__("a3"), p __asm__("a5") = start, x __asm__("a0") = seed; __asm__ volatile ( \
    ".balign 8\n1: mul %0,%2,%4\n xor %0,%0,%5\n" store ".rept " #n "\n nop\n .endr\n" next \
    : "=&r"(v), "=&r"(w), "+r"(p) : "r"(TEST), "r"(K), "r"(x), "r"(TEST + N - 4) : "memory"); } while (0)
#define DOWN " addi %2,%2,-4\n bgeu %2,%3,1b\n"
#define UP   " addi %2,%2,4\n bgeu %6,%2,1b\n"
#define CASE(n) case n: switch (k) { \
    case 0: LOOP(n, TEST + N - 4, " sw %0,0(%2)\n", DOWN); break; \
    case 1: LOOP(n, TEST + N - 4, " nop\n sw %0,0(%2)\n", DOWN); break; \
    case 2: LOOP(n, TEST + N - 4, " sw %0,0(%2)\n lw %1,0(%2)\n", DOWN); break; \
    case 3: LOOP(n, TEST + N - 4, " nop\n sw %0,0(%2)\n lw %1,0(%2)\n", DOWN); break; \
    case 4: LOOP(n, TEST, " sw %0,0(%2)\n", UP); break; \
    case 5: LOOP(n, TEST, " nop\n sw %0,0(%2)\n", UP); break; \
    case 6: LOOP(n, TEST, " sw %0,0(%2)\n lw %1,0(%2)\n", UP); break; \
    case 7: LOOP(n, TEST, " nop\n sw %0,0(%2)\n lw %1,0(%2)\n", UP); break; \
    } break;

static void run(u32 k, u32 n, u32 seed) {
    switch (n) {
    CASE(0) CASE(1) CASE(2) CASE(3) CASE(4) CASE(5) CASE(6) CASE(7)
    CASE(8) CASE(9) CASE(10) CASE(11) CASE(12) CASE(13) CASE(14) CASE(15)
    }
}
static u32 ones(u32 x) { u32 c = 0; for (; x; x &= x - 1) c++; return c; }
static u32 cyc(void) { u32 c; __asm__ volatile ("csrr %0, mcycle" : "=r"(c)); return c; }

int main(void) {
    u32 t0 = cyc();
    for (u32 i = 0; i < sizeof(struct res) / 4; i++) ((volatile u32 *)RES)[i] = 0;
    for (u32 k = 0; k < 8; k++)
        for (u32 n = 0; n < 16; n++)
            for (u32 s = 1; s <= SEEDS; s++) {
                u32 seed = s * 0x9e3779b9u, step = k < 4 ? -4u : 4u;
                run(k, n, seed);
                for (u32 a = TEST; a < TEST + N; a += 4) {
                    u32 got = *(volatile u32 *)a, want = a * K ^ seed;
                    if (got != want) {
                        u32 lost = want & ~got;
                        RES->count[k][n]++; RES->wrong++; RES->bit2 += a >> 2 & 1;
                        RES->lost += ones(lost); RES->gained += ones(got & ~want);
                        RES->next0 += ones(lost & ~((a + step) * K ^ seed));
                    }
                }
            }
    RES->stored = SEEDS * N / 4;
    RES->cycles = cyc() - t0;
    RES->magic = 0x5eeb0000;
    for (;;) {}
}

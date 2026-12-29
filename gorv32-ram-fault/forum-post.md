GoRV32: a store to the On-Chip RAM clears bits of the word stored before it

A loop that stores words from high to low addresses in the GoRV32's On-Chip RAM corrupts them: some bits written as 1 read as 0. The same loop on a block RAM on the AHB slave port of the same GoRV32, in the same bitstream, has no errors.

    1:  mul  a4, a5, a6      # the value: from the address and a seed
        xor  a4, a4, a0
        sw   a4, 0(a5)
        addi a5, a5, -4
        bgeu a5, t1, 1b

Of 24,576 words stored, about 620 are wrong in the On-Chip RAM, and 0 in the block RAM.

Setup: Tang Nano 20K (GW2AR-LV18QN88C8/I7), Gowin EDA V1.9.12.04, Gowin_GoRV32 1.0, 24 MHz. No setup or hold violations. One board tested.

What I found:

- Every wrong word has address bit 2 set.
- Bits only change from 1 to 0. For 96 % of the lost bits, the next store, to the word below, writes a 0 at the same bit. It looks as if that store also reaches the word stored just before it.
- At 12 MHz, with the same placement and routing, the errors are nearly the same. So it is not a setup time problem.
- It depends on the instructions in the loop. I tested 128 variants: the same 16 fail with 32 and 64 KiB of On-Chip RAM, with all ports and with UART1 only. Stores from low to high addresses never failed.

Impact: compiled C code can contain such a loop, for example a copy from the end to the start. A program can start to fail after an unrelated change.

Questions:

1. Is this a known fault of the GoRV32 1.0 On-Chip RAM?
2. Is there a fix, or a setting that avoids it?
3. Are other devices, such as the GW5A, affected?

The attached zip has the bitstreams, test programs, sources, timing reports and results. The README has the steps: load one bitstream, run one script. It needs a CMSIS-DAP probe on the JTAG pins, openFPGALoader and OpenOCD.

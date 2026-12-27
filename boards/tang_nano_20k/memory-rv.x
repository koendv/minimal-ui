/* The Gowin GoRV32 of clut-dma's RISC-V build with fbmem
   (fpga/tang_nano_20k_riscv_fbmem). A store to the GoRV32's On-Chip RAM
   can change a bit of a word stored before it (CLUT-ENGINE-PLAN.md):
   the firmware stores nothing there. The On-Chip RAM, 32 KiB, holds what
   the debugger loads and the core only reads: the code, the constants,
   the fonts (.font), the initial values of .data. fbmem, a dual-port block
   RAM of 32 KiB on the AHB slave port, holds the rest: .data, .bss, the
   stack, and what clut_dma reads, the cluts (.clut, loaded with the code),
   the bitmap and the tile map (.fbmem). */
MEMORY
{
  ROM : ORIGIN = 0x40000000, LENGTH = 32K   /* On-Chip RAM */
  RAM : ORIGIN = 0xE8000000, LENGTH = 32K   /* fbmem */
}

REGION_ALIAS("REGION_TEXT", ROM);
REGION_ALIAS("REGION_RODATA", ROM);
REGION_ALIAS("REGION_DATA", RAM);
REGION_ALIAS("REGION_BSS", RAM);
REGION_ALIAS("REGION_HEAP", RAM);
REGION_ALIAS("REGION_STACK", RAM);

SECTIONS
{
  .font : ALIGN(4) { *(.font .font.*) } > ROM
  .clut : { *(.clut .clut.*) } > RAM
  .fbmem (NOLOAD) : ALIGN(8) { *(.fbmem .fbmem.*) } > RAM
  /* the unwind tables of core (3.7 KB), useless with panic-halt;
     -C force-unwind-tables=no does not remove them */
  /DISCARD/ : { *(.eh_frame .eh_frame_hdr) }
} INSERT BEFORE .bss;

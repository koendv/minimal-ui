/* The Gowin GoRV32 of clut-dma's RISC-V build (fpga/tang_nano_20k_riscv):
   one On-Chip RAM of 32 KiB for everything, loaded over JTAG. clut_dma
   reads it over its AHB master: the cluts (.clut), the fonts (.font), the
   bitmap and the tile map (.fbmem) may lie anywhere in it. The stack: the
   rest of the RAM. */
MEMORY
{
  RAM : ORIGIN = 0x40000000, LENGTH = 32K
}

REGION_ALIAS("REGION_TEXT", RAM);
REGION_ALIAS("REGION_RODATA", RAM);
REGION_ALIAS("REGION_DATA", RAM);
REGION_ALIAS("REGION_BSS", RAM);
REGION_ALIAS("REGION_HEAP", RAM);
REGION_ALIAS("REGION_STACK", RAM);

SECTIONS
{
  .font : ALIGN(4) { *(.font .font.*) } > RAM
  .clut : { *(.clut .clut.*) } > RAM
  .fbmem (NOLOAD) : ALIGN(8) { *(.fbmem .fbmem.*) } > RAM
  /* the unwind tables of core (3.7 KB), useless with panic-halt;
     -C force-unwind-tables=no does not remove them */
  /DISCARD/ : { *(.eh_frame .eh_frame_hdr) }
} INSERT BEFORE .bss;

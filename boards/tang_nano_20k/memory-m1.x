/* The Gowin Cortex-M1 of clut-dma's ARM build (fpga/tang_nano_20k_arm):
   no flash; the debugger loads the code into ITCM. fbmem, a dual-port
   block RAM on the AHB, is the memory clut_dma reads: the cluts (.clut,
   loaded with the code), the bitmap and the tile map (.fbmem). The fonts
   (.font) in DTCM, loaded by the debugger as the code: code and fonts
   together do not fit in ITCM. */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 32K   /* ITCM */
  RAM   : ORIGIN = 0x20000000, LENGTH = 32K   /* DTCM */
  FBMEM : ORIGIN = 0x80000000, LENGTH = 16K
}

SECTIONS
{
  .font : ALIGN(4) { *(.font .font.*) } > RAM
  .clut : { *(.clut .clut.*) } > FBMEM
  .fbmem (NOLOAD) : ALIGN(8) { *(.fbmem .fbmem.*) } > FBMEM
} INSERT BEFORE .bss;
/* before .bss: after it, a section in another region would carry
   cortex-m-rt's __ebss (the end of the RAM it clears) into fbmem */

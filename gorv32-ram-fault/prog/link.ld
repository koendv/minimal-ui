ENTRY(_start)
SECTIONS {
  . = PROG;
  .text : { *(.text.start) *(.text*) *(.rodata*) *(.srodata*) }
  .bss (NOLOAD) : { *(.sbss*) *(.bss*) }
}

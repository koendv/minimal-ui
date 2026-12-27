    .section .text.start
    .globl _start
_start:
    li sp, STACK_TOP
    call main
1:  j 1b

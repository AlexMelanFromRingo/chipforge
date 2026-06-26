/* Entry trampoline for the chipforge ESP8266 stub.
 * The ROM jumps here (call0 ABI) after MEM_END. We must set up our own stack
 * pointer (a1) before any C code runs, then call the C main (which never
 * returns). _stack_top is provided by the linker script (top of a reserved
 * stack in DRAM). */
    .section .text.start, "ax"
    .literal_position
    .literal .Lsp, _stack_top
    .align 4
    .global _start
    .type _start, @function
_start:
    l32r    a1, .Lsp        /* set stack pointer to top of our DRAM stack */
    call0   stub_main       /* run the command loop (does not return) */
.Lhang:
    j       .Lhang
    .size _start, . - _start

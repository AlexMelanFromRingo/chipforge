/* Linker script for the chipforge own ESP8266 flasher stub.
 * .text -> IRAM at 0x4010d000 (entry _start is first); rodata+data -> DRAM at
 * 0x3fffacac. .bss is not loaded (we don't rely on zero-init). */
ENTRY(_start)

SECTIONS {
  . = 0x4010d000;
  .text : {
    *(.text.start)
    *(.literal .literal.*)
    *(.text .text.*)
  }

  . = 0x3fffacac;
  .data : {
    *(.rodata .rodata.*)
    *(.data .data.*)
  }

  .bss (NOLOAD) : {
    *(.bss .bss.* COMMON)
    . = ALIGN(16);
    . = . + 0x1000;     /* 4 KB stack */
    . = ALIGN(16);
    _stack_top = .;
  }
}

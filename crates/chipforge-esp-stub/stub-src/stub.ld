/* Linker script for the chipforge own ESP8266 flasher stub.
 * Layout mirrors esptool's proven ESP8266 stub regions:
 *   .text  -> IRAM at 0x4010D000
 *   .bss   -> DRAM at 0x3FFE8100 (NOLOAD; stub zeroes it itself)
 *   .data  -> DRAM right after .bss (rodata + data)
 * The ROM jumps to the entry (stub_main_8266) with a valid download-mode stack
 * already in a1, so we deliberately set up NO stack of our own. */
ENTRY(stub_main_8266)

MEMORY {
  iram : org = 0x4010D000, len = 0x2100
  dram : org = 0x3FFE8100, len = 0x13F00
}

SECTIONS {
  .text : ALIGN(4) {
    *(.literal .literal.*)
    *(.text .text.*)
  } > iram

  .bss (NOLOAD) : ALIGN(4) {
    _bss_start = ABSOLUTE(.);
    *(.bss .bss.* COMMON)
    _bss_end = ABSOLUTE(.);
  } > dram

  .data : ALIGN(4) {
    *(.rodata .rodata.*)
    *(.data .data.*)
  } > dram
}

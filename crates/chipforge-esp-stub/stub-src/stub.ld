/* Linker script for the chipforge own ESP8266 flasher stub.
 *
 * Layout matches the *effective* esptool/GPL ESP8266 stub layout:
 *   .text  -> IRAM at 0x4010D000              (loaded by host)
 *   .data  -> high DRAM at 0x3FFFACAC         (loaded by host)
 *   .bss   -> low DRAM at 0x3FFE8100, NOLOAD  (host never writes it; the stub
 *                                              zeroes it itself after taking over)
 *
 * CRITICAL: the host writes every LOADED segment into RAM *while the ROM loader
 * is still live*. The ROM's download-mode stack/state lives in LOW DRAM
 * (~0x3FFE8000+), so a loaded segment must NOT land there or it corrupts the
 * running ROM and the upload/jump dies before the stub ever starts. esptool's
 * own stub gets .data into high DRAM only because its ~76KB miniz .bss pushes it
 * up; our .bss is tiny, so we place .data high explicitly. .bss is NOLOAD, so
 * putting it low is safe — nothing is written there until the stub runs. */
ENTRY(stub_main_8266)

SECTIONS {
  . = 0x4010D000;
  .text : {
    *(.literal .literal.*)
    *(.text .text.*)
  }

  . = 0x3FFE8100;
  .bss (NOLOAD) : {
    _bss_start = ABSOLUTE(.);
    *(.bss .bss.* COMMON)
    _bss_end = ABSOLUTE(.);
  }

  . = 0x3FFFACAC;
  .data : {
    *(.rodata .rodata.*)
    *(.data .data.*)
  }
}

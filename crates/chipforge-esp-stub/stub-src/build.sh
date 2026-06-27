#!/usr/bin/env bash
# Build the chipforge own ESP8266 stub into ../stub/esp8266.json.
# Requires the xtensa-lx106 toolchain:
#   sudo apt-get install gcc-xtensa-lx106 binutils-xtensa-lx106 picolibc-xtensa-lx106-elf
set -euo pipefail
cd "$(dirname "$0")"

CC=xtensa-lx106-elf-gcc
OBJCOPY=xtensa-lx106-elf-objcopy
OBJDUMP=xtensa-lx106-elf-objdump
NM=xtensa-lx106-elf-nm

# Layout/ABI mirror the public esptool ESP8266 stub: default (call0) ABI, reuse
# the ROM download-mode stack (no -mabi flag, no custom _start). The entry is the
# asm wrapper stub_main_8266 in stub.c.
"$CC" -std=c99 -nostdlib -ffreestanding -mlongcalls -mtext-section-literals -Os \
      -Wall -Wextra -fno-builtin -T stub.ld stub.c -o stub.elf

"$OBJCOPY" -O binary -j .text stub.elf text.bin
"$OBJCOPY" -O binary -j .data stub.elf data.bin

# Pull the real linked addresses from the ELF — .data lands after .bss, so its
# start is computed by the linker, not hardcoded.
sect_vma() { "$OBJDUMP" -h stub.elf | awk -v s="$1" '$2==s{print "0x"$4}'; }
TEXT_START=$(sect_vma .text)
DATA_START=$(sect_vma .data)
ENTRY=$("$NM" stub.elf | awk '/ T stub_main_8266$/{print "0x"$1}')
BSS_START=$("$NM" stub.elf | awk '/ [ABD] _bss_start$/{print "0x"$1}')
[ -n "$ENTRY" ] || { echo "could not find stub_main_8266 symbol" >&2; exit 1; }
[ -n "$TEXT_START" ] || { echo "could not find .text VMA" >&2; exit 1; }
[ -n "$DATA_START" ] || { echo "could not find .data VMA" >&2; exit 1; }

python3 - "$ENTRY" "$TEXT_START" "$DATA_START" "$BSS_START" <<'PY'
import base64, json, sys
entry, text_start, data_start, bss_start = (int(x, 16) for x in sys.argv[1:5])
text = open("text.bin", "rb").read()
data = open("data.bin", "rb").read()
j = {
    "entry": entry,
    "text_start": text_start,
    "text": base64.b64encode(text).decode(),
    "data_start": data_start,
    "data": base64.b64encode(data).decode(),
    "bss_start": bss_start,
}
open("../stub/esp8266.json", "w").write(json.dumps(j))
print(f"entry=0x{entry:08x} text_start=0x{text_start:08x} text={len(text)}B "
      f"data_start=0x{data_start:08x} data={len(data)}B bss_start=0x{bss_start:08x}")
PY

rm -f stub.elf text.bin data.bin

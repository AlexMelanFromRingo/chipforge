#!/usr/bin/env bash
# Build the chipforge own ESP8266 stub into ../stub/esp8266.json.
# Requires the xtensa-lx106 toolchain:
#   sudo apt-get install gcc-xtensa-lx106 binutils-xtensa-lx106 picolibc-xtensa-lx106-elf
set -euo pipefail
cd "$(dirname "$0")"

CC=xtensa-lx106-elf-gcc
OBJCOPY=xtensa-lx106-elf-objcopy
NM=xtensa-lx106-elf-nm

"$CC" -nostdlib -ffreestanding -mabi=call0 -mlongcalls -mtext-section-literals -Os -Wall -Wextra \
      -fno-builtin -T stub.ld entry.S stub.c -o stub.elf

"$OBJCOPY" -O binary -j .text stub.elf text.bin
"$OBJCOPY" -O binary -j .data stub.elf data.bin

ENTRY=$("$NM" stub.elf | awk '/ T _start$/{print "0x"$1}')
[ -n "$ENTRY" ] || { echo "could not find _start symbol" >&2; exit 1; }

python3 - "$ENTRY" <<'PY'
import base64, json, sys
entry = int(sys.argv[1], 16)
text = open("text.bin", "rb").read()
data = open("data.bin", "rb").read()
j = {
    "entry": entry,
    "text_start": 0x4010d000,
    "text": base64.b64encode(text).decode(),
    "data_start": 0x3fffacac,
    "data": base64.b64encode(data).decode(),
    "bss_start": 0x3ffe8000,
}
open("../stub/esp8266.json", "w").write(json.dumps(j))
print(f"entry=0x{entry:08x} text={len(text)}B data={len(data)}B -> ../stub/esp8266.json")
PY

rm -f stub.elf text.bin data.bin

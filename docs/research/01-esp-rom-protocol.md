# ESP8266 / ESP32 Serial ROM Bootloader Protocol — Technical Reference

> Research note compiled 2026-06-26 for the `chipforge` project. Numeric values
> verified against Espressif's official `esptool` documentation and the
> `esptool` Python source (`loader.py`, `cmds.py`, `reset.py`). When targeting a
> specific newer chip, cross-check against the source at the commit you build on.

Scope: the UART download (serial bootloader) protocol used by `esptool`, covering
both the masked-ROM bootloader and the software "stub" loader. Targets the
`chipforge` native backend (`chipforge-esp`).

---

## 1. SLIP Framing

The protocol uses **SLIP (RFC 1055-style) framing** in both directions.

- Every packet **begins and ends with `0xC0`** (the SLIP END byte).
- Inside the packet, two bytes are escaped:
  - `0xC0` -> `0xDB 0xDC`
  - `0xDB` -> `0xDB 0xDD`
- The escape byte is `0xDB` (SLIP ESC). Standard SLIP names the replacements
  ESC_END (`0xDC`) and ESC_ESC (`0xDD`).

Critical implementation detail: **escaping is applied *after* the length and
checksum are computed.** The `size` header field therefore describes the
*unescaped* payload length, not the bytes on the wire. The decoder must strip
framing/escaping first, then validate `size`.

Decoder algorithm:
1. Discard bytes until a `0xC0` is seen (frame start).
2. Accumulate bytes; on `0xDB`, read the next byte: `0xDC`->emit `0xC0`,
   `0xDD`->emit `0xDB` (any other value is a protocol error).
3. On the next unescaped `0xC0`, the frame is complete.

Be lenient about a leading lone `0xC0` and `0xC0 0xC0` empty frames (seen in
traces); esptool tolerates them.

---

## 2. Command / Response Packet Structure

All packets share a fixed **8-byte header** followed by a variable payload.

### Request packet (host -> ESP)

| Offset | Size | Field | Notes |
|--------|------|-------|-------|
| 0 | 1 | Direction | `0x00` = request |
| 1 | 1 | Command | opcode (see §3) |
| 2–3 | 2 | Size | length of Data payload, little-endian |
| 4–7 | 4 | Checksum | little-endian; only meaningful for *_DATA commands |
| 8.. | N | Data | command-specific payload |

### Response packet (ESP -> host)

| Offset | Size | Field | Notes |
|--------|------|-------|-------|
| 0 | 1 | Direction | `0x01` = response |
| 1 | 1 | Command | echoes the request opcode |
| 2–3 | 2 | Size | length of Data payload, little-endian |
| 4–7 | 4 | Value | 32-bit LE; used by `READ_REG` to return the register value, else 0 |
| 8.. | N | Data | payload + trailing status bytes |

### Checksum

- Used **only** for data-bearing commands: `MEM_DATA (0x07)`,
  `FLASH_DATA (0x03)`, `FLASH_DEFL_DATA (0x11)`. Other commands ignore it
  (esptool sends `0`).
- Algorithm: **8-bit XOR** of every data byte, seeded with
  `ESP_CHECKSUM_MAGIC = 0xEF`. Stored zero-extended in the 32-bit LE field.
- For the *_DATA commands, the payload begins with a fixed metadata header
  (16 bytes for FLASH_DATA/FLASH_DEFL_DATA: `[size][seq][0][0]` then data). The
  checksum covers **only the actual data bytes after that header**.

### Status / error trailer in responses

- **Stub loader and ESP8266 ROM:** 2 status bytes.
  - `data[size-2]` = status: `0` = success, `1` = failure
  - `data[size-1]` = error code (valid only if status = 1)
- **ESP32-family ROM bootloaders:** 4 status bytes; only the **first two** carry
  status/error.

Common ROM error codes (status = 1): `0x05` invalid message, `0x06` command
failed, `0x07` invalid CRC, `0x08` flash write error, `0x09` flash read error,
`0x0A` flash read length error, `0x0B` deflate error.

A valid response has direction `0x01` and a command byte equal to the request
opcode; read responses until one matches (ignore stray packets). Always use a
per-command timeout and retry loop.

---

## 3. Command Opcodes

Values from `esptool/loader.py` (`ESP_*` constants).

| Opcode | Name | 8266 ROM | ESP32 ROM | Stub | Purpose |
|--------|------|:---:|:---:|:---:|---------|
| `0x02` | FLASH_BEGIN | ✓ | ✓ | ✓ | Begin flash write; erases region, sets params |
| `0x03` | FLASH_DATA | ✓ | ✓ | ✓ | Flash data block (checksummed) |
| `0x04` | FLASH_END | ✓ | ✓ | ✓ | End flash write; optional reboot |
| `0x05` | MEM_BEGIN | ✓ | ✓ | ✓ | Begin RAM download (load the stub) |
| `0x06` | MEM_END | ✓ | ✓ | ✓ | End RAM download; optional jump/exec |
| `0x07` | MEM_DATA | ✓ | ✓ | ✓ | RAM data block (checksummed) |
| `0x08` | SYNC | ✓ | ✓ | ✓ | Sync frame / autobaud (see §4) |
| `0x09` | WRITE_REG | ✓ | ✓ | ✓ | Write 32-bit memory/register (addr,val,mask,delay) |
| `0x0A` | READ_REG | ✓ | ✓ | ✓ | Read 32-bit register; result in response Value |
| `0x0B` | SPI_SET_PARAMS | ✗ | ✓ | ✓ | Set SPI flash geometry |
| `0x0D` | SPI_ATTACH | ✗ | ✓ | ✓ | Attach/configure SPI flash pins |
| `0x0E` | READ_FLASH_SLOW | ✓* | — | — | ROM-style slow flash read (one block/request) |
| `0x0F` | CHANGE_BAUDRATE | ✗ | ✓ | ✓ | Change UART baud rate |
| `0x10` | FLASH_DEFL_BEGIN | ✗ | ✓ | ✓ | Begin compressed (deflate) flash write |
| `0x11` | FLASH_DEFL_DATA | ✗ | ✓ | ✓ | Compressed flash data block (checksummed) |
| `0x12` | FLASH_DEFL_END | ✗ | ✓ | ✓ | End compressed flash write |
| `0x13` | SPI_FLASH_MD5 | ✗ | ✓ | ✓ | Compute MD5 of a flash region |
| `0x14` | GET_SECURITY_INFO | ✗ | ✓ (S2+) | ✓ | Secure-boot/flash-enc/eFuse state |
| `0xD0` | ERASE_FLASH | ✗ | ✗ | ✓ | Whole-chip erase (stub only) |
| `0xD1` | ERASE_REGION | ✗ | ✗ | ✓ | Erase aligned region (stub only) |
| `0xD2` | READ_FLASH | ✗ | ✗ | ✓ | Fast streaming flash read (stub only, §7) |
| `0xD3` | RUN_USER_CODE | ✗ | ✗ | ✓ | Exit stub, run loaded/user code |
| `0xD4` | FLASH_ENCRYPT_DATA | ✗ | ✗ | ✓ | Write with on-the-fly flash encryption |

\* On ESP8266, `READ_FLASH_SLOW (0x0E)` is the read path when no fast stub
`READ_FLASH` is available.

### ESP8266 vs ESP32 opcode-set differences

- ESP8266 ROM exposes only the **core set** (`0x02`–`0x0A`). No `SPI_ATTACH`,
  `SPI_SET_PARAMS`, `CHANGE_BAUDRATE`, deflate, or `SPI_FLASH_MD5` in ROM — the
  stub adds those.
- ESP32-family ROMs add `SPI_SET_PARAMS`, `SPI_ATTACH`, `CHANGE_BAUDRATE`,
  `FLASH_DEFL_*`, `SPI_FLASH_MD5`, and (S2+) `GET_SECURITY_INFO`.
- The `0xD0`–`0xDx` extended commands exist **only in the stub** on every chip.
- Chip detection is done via reading a chip-magic register (`READ_REG` of
  `0x40001000` on ESP8266 / chip-magic registers on ESP32) before relying on the
  opcode set.

---

## 4. SYNC Sequence and Entering Download Mode

After the chip is in download mode (§6), establish framing/baud lock with
`SYNC (0x08)`.

- SYNC payload = **`0x07 0x07 0x12 0x20`** + **32 × `0x55`** = 36 bytes.
- Full frame on the wire:
  `C0 00 08 24 00  00 00 00 00  07 07 12 20  55×32  C0`
- The chip replies with one SYNC response, then several garbage responses;
  drain everything for a short window after a successful SYNC.
- **Retry policy:** wrap reset + SYNC in an outer retry loop (several seconds /
  many tries). Each SYNC uses a short (~100 ms) timeout. On failure, re-toggle
  the reset lines and retry. This is the single most important robustness area.

---

## 5. The Stub Loader

The masked ROM is fixed, slow, and limited. esptool uploads a small program —
the **flasher stub** — into chip **RAM** and runs it. The stub takes over the
UART, speaking the same protocol but with optimized routines and an extended
command set. Prebuilt stub images ship inside esptool (source:
`esp-rs/esp-flasher-stub`).

Loading:
1. Connect, reset to download mode, SYNC against the ROM.
2. Download the stub via `MEM_BEGIN (0x05)` -> repeated `MEM_DATA (0x07)` ->
   `MEM_END (0x06)`. `MEM_BEGIN` declares total size/blocks/block size/load
   address; `MEM_END` gives the entry point and tells ROM to jump.
3. On start the stub emits one **unsolicited** SLIP packet, the **OHAI greeting**
   `C0 4F 48 41 49 C0` (ASCII "OHAI") — confirms the stub is running.

Adds/speeds up: optimized UART, `ERASE_FLASH/REGION`, fast `READ_FLASH`,
`RUN_USER_CODE`, `SPI_FLASH_MD5`, deflate write; 16 KB (0x4000) flash data block
vs ROM's 1 KB.

**READ_FLASH with vs without stub:** with stub -> fast `READ_FLASH (0xD2)`
streaming (§7); without stub (`--no-stub`) -> ESP8266 uses
`READ_FLASH_SLOW (0x0E)`, one small block per request (slow).

---

## 6. Auto-Reset / Entering the Bootloader

ROM enters serial download mode when **GPIO0 is LOW as EN/CHIP_PU rises**.
esptool drives this through the USB-serial adapter's modem lines.

Wiring convention: **DTR -> GPIO0**, **RTS -> EN/CHIP_PU**. Both active-low: in
pyserial `setDTR(True)` drives the line LOW (0 V). A two-transistor circuit
cross-couples them so asserting both does *not* reset the chip (so merely opening
the port doesn't force a reset). See `02-usb-uart-converters.md` for the truth
table.

### Classic reset (`ClassicReset`, default delay ≈ 0.05 s)
DTR=GPIO0, RTS=EN:
1. `setDTR(False)` -> GPIO0 HIGH
2. `setRTS(True)`  -> EN LOW (reset)
3. sleep **0.1 s**
4. `setDTR(True)`  -> GPIO0 LOW
5. `setRTS(False)` -> EN HIGH (leaves reset with GPIO0 low -> download)
6. sleep `reset_delay` (**0.05 s**)
7. `setDTR(False)` -> release GPIO0 HIGH

### Unix-style tight reset (`UnixTightReset`)
Uses combined `setDTRandRTS()` calls to avoid intermediate glitches on some
USB-serial chips / Linux drivers. Same logical effect as Classic.

### USB-JTAG / USB-Serial-JTAG reset (`USBJTAGSerialReset`)
For chips with the built-in USB-Serial-JTAG peripheral (ESP32-C3/S3/C6/H2);
DTR/RTS map to internal GPIO controls.

### Hard reset (`HardReset`, to leave bootloader)
Non-USB: `setRTS(True)` (EN low), sleep 0.1 s, `setRTS(False)`.

### Custom reset strings
esptool's `CustomReset` parses tokens: `D{0|1}` setDTR, `R{0|1}` setRTS,
`U{dtr}{rts}` combined, `W{seconds}` wait. Reproduces odd board wirings.

Manual fallback: hold BOOT (GPIO0->GND), pulse EN/RST, release BOOT.

---

## 7. Flash Read (Dump) Procedure

### A. Fast read with stub — `READ_FLASH (0xD2)`
Request payload (four 32-bit LE words):
`[offset][total_size][packet_size][max_in_flight]`
- `packet_size`: bytes per streamed data packet (esptool uses 0x1000 = 4 KB).
- `max_in_flight`: sliding-window of un-ACKed packets.

Sequence:
1. Host sends `READ_FLASH`.
2. Stub returns a standard response (status, no data).
3. Stub **streams raw SLIP packets** of flash data — **no 8-byte header**, just
   SLIP-framed raw bytes of length `packet_size` (last may be shorter).
4. After each packet, host sends a **raw 4-byte LE ACK** = cumulative bytes
   received (raw SLIP, no header). The stub won't exceed the window.
5. After all bytes are sent and ACKed, the stub sends a final **raw 16-byte MD5
   digest**. Verify it.

Implement the reader as a state machine interleaving "receive data packet" and
"send 4-byte ACK," tracking the running total.

### B. Slow read without stub
- **ESP32 ROM:** `READ_FLASH_SLOW (0x0E)`, synchronous request/response per block.
  Much slower than the stub path.
- **ESP8266 — IMPORTANT CORRECTION:** the ESP8266 ROM has **no** flash-read
  command. Verified against esptool 4.7.0 and 5.3.0 source: `ESP8266ROM` does
  **not** implement `read_flash_slow` (only `ESP32ROM` does). To read ESP8266
  flash you must either (a) upload the **stub** and use `READ_FLASH (0xD2)`, or
  (b) drive the SPI peripheral via `WRITE_REG`/`READ_REG`
  (`run_spiflash_command`) to issue the flash READ opcode `0x03`. Path (b) is
  pure-ROM and needs no code execution on the chip, but `run_spiflash_command`
  returns at most **32 bits (4 bytes) per transaction** (esptool: "Reading more
  than 32 bits back from a SPI flash operation is unsupported"), so a full 4 MB
  dump is on the order of a million multi-round-trip transactions = hours. Pure
  ROM is therefore practical only for **small reads** (chip id, MAC, flash id via
  RDID, status registers, the image header, small regions). A full backup is
  practical only via the stub.

### C. Read via MD5 / registers
- `SPI_FLASH_MD5 (0x13)`: payload `[address][size][0][0]`; returns the region
  MD5. Use for verification.
- `READ_REG`/`WRITE_REG` can drive the SPI peripheral to issue arbitrary flash
  opcodes (`run_spiflash_command`) — basis of flash-ID detection.

### D. Determining flash size (SPI flash ID -> size)
Issue SPI **RDID (`0x9F`)** via the SPI peripheral, read 24 bits:
- Manufacturer ID = low byte; device ID = remaining two bytes.
- Capacity byte (3rd RDID byte, a power-of-two exponent) maps via
  `DETECTED_FLASH_SIZES`:

```
0x12:256KB 0x13:512KB 0x14:1MB 0x15:2MB 0x16:4MB 0x17:8MB
0x18:16MB  0x19:32MB  0x1A:64MB 0x1B:128MB 0x1C:256MB
0x20:64MB  0x21:128MB 0x22:256MB
0x32:256KB 0x33:512KB 0x34:1MB 0x35:2MB 0x36:4MB 0x37:8MB
0x38:16MB  0x39:32MB  0x3A:64MB
```
Default to **4MB** if unknown. Flash geometry: sector (min erase) =
**0x1000 (4 KB)**, page = 256 B; stub flash write block = 0x4000. On ESP32,
`SPI_ATTACH`/`SPI_SET_PARAMS` first; ESP8266 ROM talks to flash directly.

---

## 8. Baud-Rate Negotiation — `CHANGE_BAUDRATE (0x0F)`

- ROM/stub start at **115200 bps** (8N1). Initial SYNC happens there.
- Payload = two 32-bit LE words `[new_baud][old_baud]`. `old_baud` is `0` for the
  ROM; for the **stub** it must be the current baud.
- After OK, reconfigure the host port, flush input, and re-SYNC.
- **Not available on ESP8266 ROM** — load the stub first to change baud on
  ESP8266. ESP32 ROMs support it directly.
- Recommendation: connect at 115200, load stub, then raise to 460800/921600.

---

## 9. Error / Timeout Handling and Retries

- **SYNC retries:** outer reset+SYNC loop; re-run reset on garbled response.
- **Per-command timeouts:** ~3 s for short commands; stretch for slow ops —
  erase scales with region size (whole-chip erase = tens of seconds),
  `SPI_FLASH_MD5` scales with size.
- **Status checking:** strip SLIP, validate direction/command, check the status
  trailer (2 bytes stub/8266, 4 bytes ESP32 ROM).
- **Stray packets:** drain residual bytes; the only legitimate unsolicited packet
  is the stub `OHAI`.
- **Flash-write resends:** resend the same `seq` block on failure; bounded
  retries then abort.
- **Read errors:** missing packet or final MD5 mismatch -> fail the dump, retry.

---

## Implementation checklist (Rust, `chipforge-esp`)

1. SLIP encode/decode with the post-checksum escaping rule.
2. Header builder/parser (dir, cmd, size LE, checksum/value LE).
3. XOR-0xEF checksum over data bytes for the three *_DATA commands only.
4. Reset state machine: Classic + UnixTight + USB-JTAG + custom-string variants.
5. SYNC with outer reset-retry loop.
6. Chip detect via chip-magic register; branch opcode set 8266 vs ESP32.
7. Optional stub upload (MEM_*), wait for `OHAI`.
8. Optional CHANGE_BAUDRATE (stub needs old_baud; ROM uses 0; 8266 needs stub).
9. Flash ID (RDID 0x9F) -> size table.
10. Dump: stub `READ_FLASH` window + 4-byte ACKs + trailing MD5; fallback
    `READ_FLASH_SLOW` (8266); verify with `SPI_FLASH_MD5`.

---

## Sources

- esptool Serial Protocol (ESP32): https://docs.espressif.com/projects/esptool/en/latest/esp32/advanced-topics/serial-protocol.html
- esptool Serial Protocol (ESP8266): https://docs.espressif.com/projects/esptool/en/latest/esp8266/advanced-topics/serial-protocol.html
- esptool Boot Mode Selection (ESP32): https://docs.espressif.com/projects/esptool/en/latest/esp32/advanced-topics/boot-mode-selection.html
- esptool Boot Mode Selection (ESP8266): https://docs.espressif.com/projects/esptool/en/latest/esp8266/advanced-topics/boot-mode-selection.html
- esptool Flasher Stub: https://docs.espressif.com/projects/esptool/en/latest/esp32/esptool/flasher-stub.html
- esptool `loader.py`: https://github.com/espressif/esptool/blob/master/esptool/loader.py
- esptool `cmds.py`: https://github.com/espressif/esptool/blob/master/esptool/cmds.py
- esptool `reset.py`: https://github.com/espressif/esptool/blob/master/esptool/reset.py
- esp-flasher-stub: https://github.com/esp-rs/esp-flasher-stub
- Quentin Santos, "Espressif's Automatic Reset": https://qsantos.fr/2025/05/09/espressifs-automatic-reset/

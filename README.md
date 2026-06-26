# chipforge

A modular, transparent, safety-first flasher/dumper for ESP microcontroller boards.

chipforge is built around three principles: **read before you write**, **fail loudly rather than silently**, and **no opaque magic**. Every protocol byte is documented and every decision is traceable. The 1.0 release is intentionally read-only, establishing the foundation before any write path ships.

## Why native-first?

`espflash` (the esp-rs Rust ecosystem tool) targets the ESP32 family and has never supported the ESP8266 — the ESP8266 is not a supported Rust-on-chip target in that ecosystem. Any tool that wants to serve a NodeMCU V3 (ESP8266) from Rust must implement the ROM serial protocol itself. chipforge does exactly that. See [docs/research/03-tooling-prior-art.md](docs/research/03-tooling-prior-art.md) for the full prior-art survey.

## Status — 1.0 (read-only)

| Feature | 1.0 | Notes |
|---|:---:|---|
| List serial ports + detect converter | yes | `chipforge ports` |
| Chip identify (kind, MAC, flash JEDEC id + size) | yes | `chipforge -p <PORT> info` |
| Firmware image header inspection (offline) | yes | `chipforge image-info <fw.bin>` |
| Compare two binary dumps (offline) | yes | `chipforge diff <a.bin> <b.bin>` |
| Flash dump / backup | **no** | Requires stub loader — planned for 1.1 |
| Flash write / erase | **no** | Planned for 1.2; gated on verified backup |

**Why can't 1.0 dump flash?** The ESP8266 ROM bootloader has no flash-read command. Reading flash requires uploading a small stub to RAM first. That stub support is the primary goal of 1.1.

**Why is write gated on backup?** chipforge will refuse to erase or write until a verified backup of the current flash contents exists. This is a hard policy, not a soft warning.

## Install / build

Prerequisites: Rust toolchain (stable, 1.85+).

```
cargo build --release
```

The binary is at `target/release/chipforge`. No extra dependencies are required on Linux or Windows; the serialport crate bundles what it needs.

### License note on future stub support

The GPL-licensed Espressif flasher stub, required for flash dump in 1.1, will be isolated in a separate, optional, default-off crate. The three workspace crates (`chipforge-core`, `chipforge-esp`, `chipforge-cli`) are all MIT OR Apache-2.0.

## Quickstart

**List ports and detect converters:**
```
chipforge ports
chipforge ports --json
```

**Identify connected chip** (put the board in download mode first — see below):
```
chipforge -p /dev/ttyUSB0 info          # Linux
chipforge -p COM6 info                  # Windows
chipforge -p /dev/ttyUSB0 info --json
```

**Parse a firmware image header (no board needed):**
```
chipforge image-info firmware.bin
```

**Diff two binary dumps (no board needed):**
```
chipforge diff before.bin after.bin
```

### Platform notes

- **Windows:** ports appear as `COMx` (e.g. `COM6`). Install the CH340 driver from WCH if Windows doesn't recognise the board.
- **Linux:** ports are typically `/dev/ttyUSB0`. Add your user to the `dialout` group (`sudo usermod -aG dialout $USER`) and log out/in.
- **WSL2:** WSL2 cannot see USB serial devices directly. Either use `usbipd-win` to forward the COM port into WSL2, or build and run the Windows binary natively against the COM port — no usbipd required.

### Environment variables

| Variable | Equivalent flag | Example |
|---|---|---|
| `CHIPFORGE_PORT` | `-p / --port` | `/dev/ttyUSB0` or `COM6` |
| `CHIPFORGE_BAUD` | `-b / --baud` | `115200` |
| `CHIPFORGE_BACKEND` | `--backend` | `native` (only working option in 1.0) |

### Global flags summary

| Flag | Default | Description |
|---|---|---|
| `-p / --port` | auto-detect | Serial port |
| `-b / --baud` | `115200` | Initial baud rate |
| `--backend native\|espflash` | `native` | Protocol backend (only `native` works in 1.0) |
| `--json` | off | Emit machine-readable JSON |
| `-v / --verbose` | off | Increase log verbosity (repeat for more) |

## NodeMCU V3 download mode

The NodeMCU V3 (LoLin) uses a **CH340G** USB-UART converter with DTR and RTS wired to GPIO0 and EN respectively. chipforge triggers download mode automatically via the "classic reset" sequence: RTS pulses EN low while DTR holds GPIO0 low, then both release.

**Manual fallback** (if auto-reset doesn't work):

1. Hold the **FLASH** button (pulls GPIO0 low).
2. Tap the **RST** button briefly (pulses EN).
3. Release **FLASH**.

The board is now in ROM download mode. Run your `chipforge` command within a few seconds.

See [docs/research/04-nodemcu-v3-hardware.md](docs/research/04-nodemcu-v3-hardware.md) for the full hardware reference including boot strapping pins, CH340G wiring, and flash chip details.

## Safety

- **1.0 is read-only.** There is no write or erase code path in the codebase.
- **Backup-before-write gate:** starting from 1.2, chipforge will refuse to write or erase unless a verified backup (content hash + metadata sidecar) of the current flash exists.
- **Flash-size guard:** write operations (1.2+) will refuse to write beyond the detected flash size.
- **No silent failures:** every protocol error surfaces as a typed `Error` variant. chipforge never swallows a CRC mismatch or an unexpected response.

## Comparison

| Feature | esptool.py | espflash | chipforge 1.0 |
|---|:---:|:---:|:---:|
| ESP8266 support | yes | **no** | yes |
| ESP32 family support | yes | yes | partial (future) |
| Flash dump / backup | yes | yes | 1.1 (stub required) |
| Flash write / erase | yes | yes | 1.2 (backup-gated) |
| Chip identify (offline-safe reads) | yes | yes | yes |
| List ports + converter detect | yes | yes | yes |
| Offline image-info inspect | yes | partial | yes |
| Diff two dumps | no | no | yes |
| Pure Rust, no Python runtime | no | yes | yes |
| MIT / Apache-2.0 license | no (GPL-2) | Apache-2.0 | yes |
| Safety-first backup gate | no | no | yes (1.2+) |

espflash's `board-info` / `list-ports` require the ESP32 family — it does not speak to ESP8266 at all. See [docs/research/03-tooling-prior-art.md](docs/research/03-tooling-prior-art.md).

## License

Licensed under either of:

- MIT license ([LICENSE-MIT](LICENSE-MIT) or https://opensource.org/licenses/MIT)
- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or https://www.apache.org/licenses/LICENSE-2.0)

at your option.

The optional stub loader crate (planned for 1.1), which incorporates GPL-licensed Espressif stub code, will be kept in a separate crate that is **not** a default workspace member and **not** linked unless you opt in.

## Further reading

- [docs/research/01-esp-rom-protocol.md](docs/research/01-esp-rom-protocol.md) — SLIP framing and ROM bootloader protocol
- [docs/research/02-usb-uart-converters.md](docs/research/02-usb-uart-converters.md) — CH340, CP210x, FT232R, and auto-reset wiring
- [docs/research/03-tooling-prior-art.md](docs/research/03-tooling-prior-art.md) — esptool.py, espflash, and prior-art flashers
- [docs/research/04-nodemcu-v3-hardware.md](docs/research/04-nodemcu-v3-hardware.md) — NodeMCU V3 hardware reference
- [docs/design/architecture.md](docs/design/architecture.md) — crate graph and trait seams
- [docs/design/adding-a-chip.md](docs/design/adding-a-chip.md) — how to add a new chip family
- [docs/design/adding-a-converter.md](docs/design/adding-a-converter.md) — how to add a USB-UART converter

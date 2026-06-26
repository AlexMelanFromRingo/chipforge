# chipforge — Design Document

- **Date:** 2026-06-26
- **License:** **MIT OR Apache-2.0** for all crates we author (the owner keeps the
  freedom to relicense or close the code). Any GPL-derived component (the
  Espressif stub) is isolated in a separate, optional, default-off crate so it
  never contaminates the permissive build. See §2 Backends → Licensing.
- **Status:** Approved (pending written-spec review)
- **Supersedes:** the `esp3286-node-mcu-writer` placeholder crate
- **Research backing:** `docs/research/01..04` (ESP ROM protocol, USB-UART
  converters, tooling prior art, NodeMCU V3 hardware)

## 1. Purpose & Motivation

A modular, trustworthy command-line tool (with an optional TUI) to **flash, dump,
erase, inspect, and monitor** microcontroller boards — starting with the user's
**NodeMCU V3 (LoLin)**: an ESP8266EX module behind a **CH340G** USB-UART bridge.

Existing hobbyist flashers are opaque GUIs ("a window the size of CPU-Z with a
chip dropdown, a `.bin` picker, and a weird background image") that hide what
they do to the device. `chipforge` replaces that with a transparent, scriptable,
safety-first tool whose architecture is explicitly built to extend to more
controllers and more USB-UART converters.

### Goals
1. Safely back up and flash the user's NodeMCU V3 — **without ever having the
   physical device during development** (the device is single, with no firmware
   backup). The tool must therefore be fully testable in software.
2. A clean CLI as the primary surface; an optional TUI for interactive use.
3. **Two interchangeable protocol backends** behind one trait: an `espflash`
   wrapper (reliable, broad ESP coverage) and a native from-scratch
   SLIP/ROM-protocol implementation (full control, educational), developed on
   separate branches.
4. Coverage of the whole **ESP family** (ESP8266, ESP32/S2/S3/C3, …).
5. A modular core that makes adding a new chip or converter a well-defined,
   documented task.

### Non-goals (v1)
- No eFuse **burning**, no arbitrary register pokes by default, no flash
  encryption / secure-boot **provisioning** (read-only status only).
- No web/browser flashing, no Improv Wi-Fi provisioning.
- Non-ESP chips (AVR/STM32) are an **architectural** target only — traits must
  not assume ESP, but no non-ESP backend ships in v1.

## 2. Architecture Overview

A Cargo **workspace** separates the protocol-agnostic core from backends and UI.

```
chipforge/                       (workspace root; package renamed from esp3286-...)
├── Cargo.toml                   # [workspace] members
├── crates/
│   ├── chipforge-core/          # traits, domain types, safety orchestration
│   ├── chipforge-esp/           # native ESP backend: SLIP + ROM/stub protocol
│   ├── chipforge-espflash/      # espflash-wrapper backend (feature-gated)
│   └── chipforge-cli/           # binary: clap CLI (+ ratatui TUI next iteration)
└── docs/                        # research/, design/, user docs, README
```

### Core trait hierarchy (`chipforge-core`)

- **`Transport`** — a byte channel with serial controls.
  ```rust
  pub trait Transport: Read + Write {
      fn set_dtr(&mut self, level: bool) -> Result<()>;
      fn set_rts(&mut self, level: bool) -> Result<()>;
      fn set_baud(&mut self, baud: u32) -> Result<()>;
      fn flush_input(&mut self) -> Result<()>;
  }
  ```
  Implementations: `SerialTransport` (real, `serialport`), `MockTransport` (tests).

- **`Resetter`** — enters/leaves the bootloader by driving DTR/RTS.
  Variants: `ClassicReset`, `UnixTightReset`, `UsbJtagReset`, `CustomReset(str)`,
  `HardReset`. (Sequences: `docs/research/01` §6, `docs/research/02` §4.)

- **`Converter`** — a USB-UART bridge descriptor: `name`, `(vid,pid)` match set,
  default `Resetter`, recommended max baud. Built-ins: CH340G, CH9102, CP210x,
  FT232, Espressif-native-USB. Detection via `serialport` VID/PID.

- **`Chip`** — a target descriptor: family, opcode availability, block sizes,
  flash-detect strategy, reset default. The native backend ships `Esp8266` first
  (the user's actual device); the ESP32 family is added later (native ROM support
  and/or the espflash backend).

- **`Programmer`** — the high-level operations the UI calls. **This is the
  backend seam.**
  ```rust
  pub trait Programmer {
      fn connect(&mut self, opts: &ConnectOpts) -> Result<()>;
      fn chip_info(&mut self) -> Result<ChipInfo>;       // id, MAC, flash JEDEC/size, features
      fn read_flash(&mut self, addr: u32, len: u32, sink: &mut dyn ProgressSink) -> Result<Vec<u8>>;
      fn write_flash(&mut self, addr: u32, data: &[u8], opts: &WriteOpts, sink: &mut dyn ProgressSink) -> Result<()>;
      fn erase(&mut self, region: EraseRegion) -> Result<()>;
      fn md5(&mut self, addr: u32, len: u32) -> Result<[u8; 16]>;
      fn security_info(&mut self) -> Result<SecurityInfo>; // read-only
      fn reset(&mut self, mode: ResetMode) -> Result<()>;
  }
  ```

### Backends (implementations of `Programmer`)

> **Key constraint (verified):** `espflash` has **never** supported the ESP8266
> — it is part of the esp-rs (Rust-on-chip) ecosystem and the ESP8266 is not a
> Rust target. Checked across espflash 1.0.0, 1.7.0, 2.1.0, 3.x, and 4.4.0: zero
> ESP8266 references. No other maintained Rust crate flashes the ESP8266 either.
> Therefore the user's actual NodeMCU V3 (ESP8266) can **only** be served by our
> own native implementation. This is why the native backend is the default and
> ships first.

- **`NativeBackend`** (`chipforge-esp`, feature `backend-native`, **default**) —
  a from-scratch Rust implementation of the Espressif serial bootloader protocol
  per `docs/research/01`, i.e. an **esptool-compatible flasher written in Rust**
  (no Python, no wrapper). SLIP codec, command framing, XOR-0xEF checksum, reset
  strategies, SYNC + retry loop, chip detect, RDID flash sizing via
  `run_spiflash_command`, small-region flash reads via the SPI peripheral
  (pure ROM). Ships ESP8266 first; broadens toward full esptool parity (ESP32 ROM
  read, deflate) in later increments. This is the path to the user's real device.

  **ESP8266 flash-read reality (verified against esptool 4.7.0 & 5.3.0):** the
  ESP8266 ROM has **no** flash-read command (only ESP32 ROM implements
  `READ_FLASH_SLOW`). Worse, the ROM `run_spiflash_command` path on ESP8266 does
  not configure the SPI address-length register (esptool's ESP8266 branch only
  sets MOSI/MISO bit-lengths), so **addressed** flash reads (`0x03`) are not
  supported either — this is precisely why esptool never implemented an ESP8266
  ROM read. Therefore, over pure ROM the native backend can reliably do only
  **non-addressed** SPI commands: chip detect (`READ_REG` magic), MAC
  (`READ_REG` OTP), flash JEDEC id + size (RDID `0x9F`), flash status (RDSR).
  **Reading any flash content — even one byte — requires a stub** (`READ_FLASH
  0xD2`). To preserve
  the project owner's freedom to relicense/close the code, the stub is **never**
  bundled into the permissive crates:

  - `chipforge-esp-stub-gpl` — a **separate, optional** crate (feature
    `stub-gpl`, **default OFF**) embedding Espressif's ESP8266 stub. It is
    **GPL-2.0-or-later**; enabling the feature makes *that build* GPL. The CLI
    surfaces it via `--stub` (and refuses unless the feature is compiled in).
  - `chipforge-esp-stub` — a **future** first-class **MIT/Apache** stub of our
    own (own ESP8266 LX106 RAM stub), giving fast backup with no GPL. Its own
    increment.

  Default permissive build: small ROM reads now; fast full backup via opt-in
  GPL stub or (later) the own MIT stub.

- **`EspflashBackend`** (`chipforge-espflash`, feature `backend-espflash`) — wraps
  the `espflash` library (`Flasher`/`Connection`, pinned 4.4.0, built with
  `default-features = false, features = ["serialport"]`). Adds the **ESP32 family**
  (Esp32, C2/C3/C5/C6/C61, H2, P4, S2, S3) and tested stub loaders nearly for
  free. Added after the native backend is proven. Verified espflash 4.4.0 API
  (ground-truth from crate source): `Flasher::connect(connection, use_stub,
  verify, skip, chip: Option<Chip>, baud: Option<u32>)`, `read_flash(offset,
  size, block_size, max_in_flight, file_path)`, `write_bin_to_flash(addr, data,
  &mut dyn ProgressCallbacks)`, `erase_flash()`, `erase_region(offset, size)`,
  `checksum_md5(addr, length) -> u128`, `device_info() -> DeviceInfo`,
  `flash_detect() -> Option<FlashSize>`, `security_info() -> SecurityInfo`.
  `Connection::new(serial: Port, port_info: UsbPortInfo, after, before, baud)`.

The CLI selects via `--backend native|espflash` (default `native`). Selecting
`espflash` with an ESP8266 target is rejected with a clear error.

### Data flow (e.g. `chipforge flash --addr 0x0 fw.bin --verify`)
1. CLI parses args -> `ConnectOpts`, `WriteOpts`.
2. Detect/resolve port -> build `SerialTransport` + chosen `Resetter` (from the
   detected `Converter` default, overridable).
3. Instantiate the selected `Programmer` backend; `connect()` (reset -> SYNC ->
   optional stub -> optional baud bump -> chip detect).
4. **Safety:** unless `--no-backup`, `read_flash` the whole chip to
   `~/.chipforge/backups/<ts>-<mac>.bin` first.
5. **Safety:** compare declared/auto flash size vs JEDEC detect; warn/abort on
   mismatch (`docs/research/04` §6).
6. `write_flash(...)` with progress; if `--verify`, compare `md5()` of the
   written region against the local file's MD5.
7. `reset(HardReset)` to run the app.

## 3. Command Surface (CLI)

```
chipforge ports                          # list ports + converter detect (VID/PID)
chipforge info        [-p PORT]          # chip id, MAC, flash size/JEDEC, features (read-only)
chipforge backup      -o fw.bin [...]    # FULL flash dump + fw.bin.json sidecar (metadata)
chipforge dump        --addr A --size N -o part.bin
chipforge flash       --addr 0x0 fw.bin [--verify] [--no-backup] [--flash-size detect]
chipforge erase       [--region A:LEN]
chipforge verify      --addr A fw.bin    # MD5 compare of region vs file
chipforge monitor     [--baud N]         # serial monitor (Ctrl+R reset, Ctrl+C exit)
chipforge image-info  fw.bin             # offline image-header parse
chipforge diff        a.bin b.bin        # compare two dumps
chipforge security    [-p PORT]          # read-only secure-boot/flash-enc/efuse summary
chipforge tui                            # interactive TUI (next iteration)
```

Global flags: `--backend native|espflash`, `--port/-p`, `--baud/-b`,
`--chip`, `--reset classic|unix|usb-jtag|custom:<seq>`, `--no-stub`, `--json`
(machine-readable output), `-v/--verbose`. Env: `CHIPFORGE_PORT`,
`CHIPFORGE_BAUD`, `CHIPFORGE_BACKEND`.

## 4. TUI (next iteration, architecture ready now)

`ratatui` + `crossterm`: port picker (with converter detect), chip/operation
selection, progress bars for backup/flash, scrolling log panel, embedded serial
monitor pane. The TUI calls the same `Programmer` trait as the CLI — no protocol
logic in the UI layer. Not built in the first increment, but the core API is
shaped so it requires no core changes to add.

## 5. Safety Model (first-class — the device has no backup)

- **Backup-before-write by default:** `flash`/`erase` first dump the full chip to
  `~/.chipforge/backups/<ts>-<mac>.bin`; disabled only by explicit `--no-backup`.
- **Verify by MD5** after writes (`SPI_FLASH_MD5` / backend equivalent).
- **Flash-size guard:** warn/abort when the declared size differs from JEDEC
  detect (prevents RF-cal/system-param corruption — `docs/research/04` §6).
- **eFuse/security read-only.** No burn path exists in the code.
- **`--dry-run`** for destructive operations (prints the plan, touches nothing).
- **Backup metadata sidecar** (`*.json`): chip, MAC, flash JEDEC id + size,
  converter, backend, tool version, timestamp, MD5 of the dump.

## 6. Testing Strategy (no physical hardware available)

The device cannot be used during development, so testability is designed in:

- **SLIP codec unit tests** — round-trip encode/decode, escaping `0xC0`/`0xDB`,
  malformed-frame handling.
- **Frame builder/parser tests** — header layout, XOR-0xEF checksum over the
  three `*_DATA` commands, byte-exact fixtures taken from `docs/research/01`
  (e.g. the SYNC frame `C0 00 08 24 00 …`).
- **`MockTransport` + a minimal ESP8266 ROM simulator** — answers SYNC,
  READ_REG (chip magic), FLASH_BEGIN/DATA/END, READ_FLASH (window + ACK + MD5),
  SPI_FLASH_MD5 with correct SLIP frames. Integration tests run `NativeBackend`
  end-to-end against the simulator, no hardware.
- **CLI snapshot tests** — `assert_cmd` + `insta` for argument parsing, help, and
  `--json` output shape.
- **espflash backend** — tested at the type-adaptation layer; full hardware e2e
  is documented as a **manual test checklist** in the README for when the user
  has the device.

## 7. Documentation Deliverables

- `docs/research/01..04` — the cited research notes (done).
- `docs/design/` — a short `architecture.md` plus `adding-a-backend.md` /
  `adding-a-chip.md` how-tos (this canonical design doc stays in
  `docs/superpowers/specs/`).
- `README.md` — quickstart, install, safety notes, esptool/espflash comparison,
  NodeMCU V3 flash/download-mode guide.
- `CONTRIBUTING.md` — how to add a chip or converter (the modularity payoff).

## 8. Dependencies

`serialport`, `espflash` (default-features off, backend), `clap` (derive),
`ratatui` + `crossterm` (TUI, later), `indicatif` (CLI progress), `md-5`,
`serde` + `serde_json` (sidecar / `--json`), `thiserror` + `anyhow`, `tracing` +
`tracing-subscriber`. Dev: `assert_cmd`, `insta`, `predicates`. Edition 2024.

## 9. Branch / Delivery Plan

Delivery is split into focused increments. Each gets its own implementation plan
(`writing-plans`) and is merged to `main` before the next begins, so there is
always a working, useful tool on `main`. Ordering reflects the verified
constraint that **only our native backend can touch the ESP8266** (§2), and the
user's directive that the first real-hardware operation be a **verified,
read-only backup**.

### Increment 1.0 — Native ESP8266, read-only (this iteration)
**Scope:** `chipforge-core` (traits + domain types) + `chipforge-esp`
(`NativeBackend`, **read paths only**) + `chipforge-cli` (read-only commands) +
`MockTransport` + ESP8266 ROM simulator + tests + docs/README + dual
MIT/Apache license files.
Native pieces (all pure ROM, MIT/Apache): SLIP codec, command frame
encode/decode + XOR-0xEF checksum, reset strategies (Classic + Unix-tight),
serial + mock transport, SYNC + reset retry loop, ESP8266 chip-magic detect,
`run_spiflash_command` (SPI peripheral driver), RDID flash-size detect, MAC read,
image-header parse, **small-region flash read** via SPI. Verified backup of small
regions (read twice + compare + sidecar metadata).
CLI: `ports`, `info`, `dump` (small regions), `image-info`, `diff`. A `backup`
command is present but, without a stub feature compiled in, reads via pure ROM
and **warns it is impractically slow for full flash**; it points the user to the
opt-in stub (1.1) for fast full backup.
**No write/erase code exists in this increment — zero risk to the single device.**
**Branch:** `feat/native-esp8266-readonly` -> `main`.

### Increment 1.1 — Optional GPL stub: fast full backup
**Scope:** `chipforge-esp-stub-gpl` (separate crate, **GPL-2.0-or-later**,
feature `stub-gpl`, **default OFF**) embedding Espressif's ESP8266 stub; stub
upload (`MEM_BEGIN/DATA/END`, wait `OHAI`), fast `READ_FLASH (0xD2)` window +
ACK + MD5, `SPI_FLASH_MD5` device-side verify. CLI `--stub` flag (errors if the
feature is not compiled in). Fast, verified **full** backup becomes available
without touching the permissive default build.
**Branch:** `feat/stub-gpl` -> `main`.

### Increment 1.2 — Native write path
**Scope:** `ERASE_FLASH`/`ERASE_REGION`, `FLASH_BEGIN/DATA/END` write, optional
`CHANGE_BAUDRATE`. CLI: `flash`, `erase`, `verify`. Full safety model
(auto-backup-before-write, flash-size guard, `--dry-run`). Exercised against the
simulator first; first real-hardware write only after a verified backup exists.
**Branch:** `feat/native-write` -> `main`.

### Increment 1.3 — Own MIT stub (no GPL)
**Scope:** `chipforge-esp-stub` — our own ESP8266 LX106 RAM stub (MIT/Apache),
giving fast backup/flash with zero GPL. Becomes the default fast path; the GPL
stub crate becomes a fallback/cross-check.
**Branch:** `feat/own-stub` -> `main`.

### Increment 1.4 — espflash backend (ESP32 family)
`chipforge-espflash` (`EspflashBackend`) over espflash 4.4.0 for the ESP32
family; `--backend espflash`. ESP8266 selection routes to native automatically.

### Increment 1.5 — TUI (later)
`ratatui`/`crossterm` interactive surface over the same `Programmer` trait (§4);
no core changes required.

The `chipforge-espflash` crate is scaffolded (empty/stub) in the 1.0 workspace so
the layout is stable, but no espflash code ships until 1.4.

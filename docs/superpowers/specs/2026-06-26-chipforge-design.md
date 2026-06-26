# chipforge — Design Document

- **Date:** 2026-06-26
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
  flash-detect strategy, reset default. Built-ins: `Esp8266`, `Esp32` (+S2/S3/C3
  via the espflash backend in v1; native backend ships `Esp8266` first).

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

### Backends (two implementations of `Programmer`)

- **`EspflashBackend`** (`chipforge-espflash`, feature `backend-espflash`,
  **default**) — wraps the `espflash` library `Flasher`/`Connection`. Maps
  `chipforge` types to/from espflash. Gets the whole ESP family and the tested
  stub loaders nearly for free. Built on branch `feat/backend-espflash`.

- **`NativeBackend`** (`chipforge-esp`, feature `backend-native`) — implements the
  protocol from scratch per `docs/research/01`: SLIP codec, command framing,
  XOR-0xEF checksum, SYNC + reset retry loop, optional stub upload (wait `OHAI`),
  `READ_FLASH` sliding-window dump with 4-byte ACKs + trailing MD5, RDID flash
  sizing, `SPI_FLASH_MD5` verify. Starts with ESP8266. Built on branch
  `feat/backend-native`.

The CLI selects via `--backend espflash|native` (default `espflash`).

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

Global flags: `--backend espflash|native`, `--port/-p`, `--baud/-b`,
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
always a working, useful tool on `main`.

### Increment 1.0 — Pragmatic (this iteration)
**Scope:** `chipforge-core` (traits + domain types + safety orchestration) +
`chipforge-espflash` (the default, battle-tested `EspflashBackend`) +
`chipforge-cli` (full CLI) + safety model (auto-backup, MD5 verify, flash-size
guard, read-only eFuse) + docs/README.
**Outcome:** a complete, useful, low-risk tool that cannot brick the device,
exercising the `Programmer` trait and proving the CLI/UX.
**Branch:** `feat/backend-espflash` -> `main`.

> Rationale (from review): doing both backends at once over-scopes the first
> release. Shipping espflash first yields a working product and lets the
> `Programmer` trait, CLI, and safety logic settle before the native protocol
> work begins.

### Increment 1.1 — Exploratory (next iteration)
**Scope:** `chipforge-esp` (`NativeBackend` — SLIP codec, ROM/stub protocol,
`READ_FLASH` window dump, RDID sizing, `SPI_FLASH_MD5`) + `MockTransport` +
ESP8266 ROM simulator + integration tests. Focus is purely on bytes/protocol/
simulator, against the now-proven architecture.
**Branch:** `feat/backend-native` -> `main`. Both backends then pass the same
command-level test matrix so behavior can be compared.

### Increment 1.2 — TUI (later)
`ratatui`/`crossterm` interactive surface over the same `Programmer` trait
(§4); no core changes required.

The crate `chipforge-esp` and the native-backend feature are scaffolded as part
of the workspace from 1.0 (empty/stub) so the layout is stable, but no native
protocol code ships until 1.1.

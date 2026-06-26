# Contributing to chipforge

Thank you for your interest. This document covers workspace layout, the testing approach, the 1.0 read-only invariant, commit style, and pointers to the extension how-tos.

## Workspace layout

```
chipforge/                    # workspace root
  Cargo.toml                  # workspace manifest, shared deps
  crates/
    chipforge-core/           # protocol-agnostic traits and domain types
      src/
        lib.rs
        transport.rs          # Transport trait + MockTransport
        reset.rs              # ResetStrategy, ClassicReset, UnixTightReset
        chip.rs               # ChipKind, ChipInfo, Mac, FlashSize
        converter.rs          # Converter, list_ports, detect_converter
        programmer.rs         # Programmer trait (backend seam)
        serial.rs             # SerialTransport (real hardware)
        backup.rs             # BackupMetadata, write_sidecar
        progress.rs           # ProgressSink, NoopProgress
        error.rs              # Error, Result
    chipforge-esp/            # Espressif serial protocol implementation
      src/
        lib.rs
        slip.rs               # SLIP framing encoder/decoder
        command.rs            # op-code constants
        frame.rs              # request/response framing
        regs.rs               # ROM register addresses and SPI bit-fields
        connection.rs         # sync, read_reg, write_reg
        spi.rs                # flash_id, read_mac
        backend.rs            # NativeBackend<T, R>: Programmer impl
        sim.rs                # Esp8266Sim: in-process simulator (test/sim feature)
    chipforge-cli/            # clap CLI, command dispatch
      src/
        main.rs
        cli.rs                # Cli struct, Command enum
        image.rs              # offline image-info parsing
        commands/
          ports.rs
          info.rs
          image_info.rs
          diff.rs
  docs/
    research/                 # background research notes (read-only reference)
    design/                   # architecture and extension how-tos
```

## Building

```
cargo build --workspace
cargo build --release         # for the shipable binary
```

The binary lands at `target/release/chipforge`.

## Running the tests

```
cargo test --workspace
```

All tests pass without hardware. No serial port, no physical board, no driver is required.

### Simulator-first testing rule

**New protocol logic must be tested against `Esp8266Sim` before any other test approach.** `Esp8266Sim` is an in-process fake ROM that speaks the real SLIP-framed serial protocol. It lives in `crates/chipforge-esp/src/sim.rs` and is available under `#[cfg(any(test, feature = "sim"))]`.

The simulator also drives the hidden `--sim` CLI flag, which swaps the real serial port for the in-process simulator, giving you a fast integration-test loop without hardware:

```
CHIPFORGE_SIM=1 cargo run -- info
```

Tests that require a physical board (e.g. baud-change timing at high speeds) belong in a separate `tests/hardware/` directory, clearly marked, and are skipped in CI by default.

## The 1.0 read-only invariant

**No code merged into the 1.0 branch may write to or erase flash.**

This is enforced at the `Programmer` trait level: `NativeBackend::read_flash` returns `Err(Error::Protocol("reading ... requires the stub loader ..."))` and no write or erase method exists on the trait yet. If you are adding new protocol commands, they must be read-only (register reads, SPI ID reads, etc.) until the 1.1 stub milestone is complete.

The backup-before-write gate will be enforced at the `Programmer` trait boundary in 1.2: `write_flash` will accept a `BackupToken` that can only be produced by a successful, hash-verified `read_flash` call.

## Adding a chip

See [docs/design/adding-a-chip.md](docs/design/adding-a-chip.md).

## Adding a USB-UART converter

See [docs/design/adding-a-converter.md](docs/design/adding-a-converter.md).

## Architecture overview

See [docs/design/architecture.md](docs/design/architecture.md).

## Commit style

Follow the conventional-commits prefix style:

| Prefix | Use for |
|---|---|
| `feat:` | New user-visible behaviour |
| `fix:` | Bug fix |
| `docs:` | Documentation only |
| `test:` | Tests only, no production change |
| `refactor:` | Code restructure, no behaviour change |
| `chore:` | Tooling, CI, dependency bumps |

Subject line: imperative, ≤72 characters, no trailing period. Examples:

```
feat: add image-info command for offline firmware inspection
fix: handle zero-length SLIP frames without panicking
docs: README, CONTRIBUTING, and architecture/extension how-tos
```

Body is optional. When useful, explain *why*, not just *what*.

## Code style

- `cargo fmt` before committing.
- `cargo clippy --workspace` should be warning-free.
- Public items need a doc-comment (`///`).
- Internal helpers can use `//` line comments.
- No `unwrap()` or `expect()` in production paths — use `?` and typed errors.

## Opening a pull request

1. Fork the repository and create a feature branch.
2. Run `cargo test --workspace` and `cargo clippy --workspace` locally.
3. Keep each PR focused on one concern.
4. Reference the relevant issue or design doc in the PR description.

# chipforge Architecture

## Crate graph

```
                 chipforge-cli  (binary: chipforge)
                /       |        \
               /        |         \  (optional, feature-gated)
              v         v          v
   chipforge-esp   chipforge-      chipforge-espflash
        |          esp-stub*       (ESP32 family, espflash lib)
        |          /                     |
        v         v                      v
   chipforge-core (traits, domain types, MockTransport)

   * stub crates (RAM loader blobs), chosen by feature:
       chipforge-esp-stub      — own MIT/Apache stub   (--features stub-own)
       chipforge-esp-stub-gpl  — Espressif GPL stub    (--features stub-gpl, separate)
```

`chipforge-core` has no knowledge of Espressif. It defines the trait seams that
the layers above implement and compose. `chipforge-esp` implements those traits
for the ESP ROM serial protocol and, when a stub feature is enabled, uploads the
selected stub blob to RAM for flash reads/writes. `chipforge-espflash` is an
optional second backend wrapping the [espflash](https://github.com/esp-rs/espflash)
library for the ESP32 family. `chipforge-cli` wires the clap argument parser to
the backends and dispatches subcommands.

| Crate | License | Default member | Purpose |
|---|---|:---:|---|
| `chipforge-core` | MIT/Apache | yes | Traits, domain types, transports |
| `chipforge-esp` | MIT/Apache | yes | ESP8266 ROM/stub protocol, `NativeBackend` |
| `chipforge-cli` | MIT/Apache | yes | CLI + TUI binary |
| `chipforge-esp-stub` | MIT/Apache | yes | Own from-scratch ESP8266 RAM stub (`stub-own`) |
| `chipforge-espflash` | MIT/Apache | yes | Optional ESP32 backend (`backend-espflash`) |
| `chipforge-esp-stub-gpl` | GPL-2.0+ | **no** | Opt-in Espressif stub (`stub-gpl`) |

## Trait seams

### `Transport`

```rust
pub trait Transport {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize>;
    fn write_all(&mut self, data: &[u8]) -> Result<()>;
    fn set_dtr(&mut self, level: bool) -> Result<()>;
    fn set_rts(&mut self, level: bool) -> Result<()>;
    fn set_baud(&mut self, baud: u32) -> Result<()>;
    fn flush_input(&mut self) -> Result<()>;
}
```

A `Transport` is a byte channel plus the two serial control lines chipforge
needs for reset sequencing. `level: true` means the line is asserted (driven
electrically low at the pin), matching the pyserial `setDTR(True)` convention
used throughout the prior art.

Implementations:

| Type | Crate | Description |
|---|---|---|
| `SerialTransport` | `chipforge-core` | Wraps a real `serialport::SerialPort` |
| `MockTransport` | `chipforge-core` | In-memory; pre-seeded reads, recorded writes/events |
| `Esp8266Sim` | `chipforge-esp` (feature `sim`) | Full in-process ROM simulator |

### `ResetStrategy`

```rust
pub trait ResetStrategy {
    fn reset_to_bootloader(&self, t: &mut dyn Transport) -> Result<()>;
    fn hard_reset(&self, t: &mut dyn Transport) -> Result<()>;
}
```

A `ResetStrategy` drives the DTR/RTS lines in the sequence that coaxes a board
into the ROM download mode, then back to normal run mode. It takes a `&mut dyn
Transport` rather than owning one, so the same transport can be shared between
the reset and the subsequent protocol exchange.

Implementations:

| Type | Description |
|---|---|
| `ClassicReset` | esptool "classic" sequence (DTR->GPIO0, RTS->EN) |
| `UnixTightReset` | timing variant for some USB-serial drivers |

The reset strategy is selected based on the USB-UART converter detected at port
open time (see `Converter::default_reset` in `chipforge-core::converter`).

### `Programmer`

```rust
pub trait Programmer {
    fn connect(&mut self) -> Result<()>;
    fn chip_info(&mut self) -> Result<ChipInfo>;
    fn read_flash(&mut self, addr: u32, len: u32, sink: &mut dyn ProgressSink)
        -> Result<Vec<u8>>;
    fn reset_run(&mut self) -> Result<()>;
}
```

`Programmer` is the backend seam the CLI calls. The CLI knows nothing about SLIP
frames, register addresses, or USB-UART quirks — it only calls `Programmer`
methods. This allows different backends (native, espflash library, future TUI)
to be swapped without touching the command code.

The primary implementation is `NativeBackend<T, R>` in `chipforge-esp`. Because
the ESP8266 ROM has no flash-read command, `read_flash` (and write/erase) require
a stub loader uploaded to RAM first — enable `--features stub-own` (own MIT stub)
or `--features stub-gpl`, and pass `--stub` at runtime. Without a stub the backend
still identifies the chip and reads MAC/JEDEC. `chipforge-espflash` provides a
second `Programmer` implementation for the ESP32 family (`--backend espflash`).
The full `Programmer` trait also carries `flash`, `erase`, `flash_md5`, and
`verify` methods (all backup-gated for destructive ops); the excerpt above shows
the read path.

## How the simulator plugs in as a Transport

`Esp8266Sim` (in `crates/chipforge-esp/src/sim.rs`) implements `Transport`.
Internally it runs a full SLIP decoder loop: bytes written to it via
`write_all()` are decoded as SLIP frames, dispatched to a command handler that
consults an in-memory register map, and the SLIP-encoded response is queued into
an output buffer that `read()` drains.

```
NativeBackend<Esp8266Sim, ClassicReset>
        |
        | write_all(SLIP frame)
        v
   Esp8266Sim::handle_request()
        |   reads/writes in-memory register map
        |   pushes SLIP response to out queue
        |
        | read(buf) drains out queue
        v
NativeBackend reads response, validates, returns Result
```

Because `Esp8266Sim` satisfies `Transport`, the complete stack from sync handshake
through register reads and SPI flash-ID reads can be tested in-process with no
hardware. The hidden `--sim` CLI flag (env: `CHIPFORGE_SIM=1`) wires
`Esp8266Sim` into the same code path as a real serial port.

## Protocol stack in chipforge-esp

```
chipforge-cli commands
      |
      | Programmer trait
      v
   NativeBackend<T, R>
      |           \
      |            ResetStrategy::reset_to_bootloader(transport)
      |
      | Connection<T>
      |   sync()         -- sends sync frames, waits for ROM ack
      |   read_reg(addr) -- READ_REG command
      |   write_reg(...) -- WRITE_REG command (SPI peripheral setup)
      |
      | spi.rs
      |   flash_id()  -- issues RDID via SPI_CMD_REG write sequence
      |   read_mac()  -- reads OTP_MAC0/1/3 registers
      |
      | frame.rs / slip.rs
      |   SLIP encode/decode, checksum
      v
   Transport (SerialTransport or Esp8266Sim)
```

## Key domain types (chipforge-core)

| Type | Description |
|---|---|
| `ChipKind` | Chip family enum, identified by `CHIP_DETECT_MAGIC_REG_ADDR` |
| `ChipInfo` | Everything learned from a connected board: kind, MAC, flash JEDEC id, flash size |
| `Mac` | 6-byte MAC address with colon-separated Display |
| `FlashSize` | Flash capacity decoded from JEDEC RDID capacity byte |
| `Converter` | Known USB-UART bridge (VID, PID, name, default reset, max baud) |
| `PortInfo` | Enumerated port with optional attached converter |
| `BackupMetadata` | Sidecar written alongside a flash dump (1.1+) |
| `ProgressSink` | Trait for progress reporting to CLI or TUI |

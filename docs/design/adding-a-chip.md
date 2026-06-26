# How to add a new chip family

This guide walks through adding support for a new Espressif chip (e.g. ESP32-S3,
ESP32-C3) to the native backend. Each step is small and independently testable.

## Step 1: Add the magic value to `ChipKind::from_magic`

File: `crates/chipforge-core/src/chip.rs`

Add a new arm to the `ChipKind::from_magic` match. The magic value is read from
`CHIP_DETECT_MAGIC_REG_ADDR` (0x40001000) by the ROM bootloader.

```rust
pub fn from_magic(magic: u32) -> ChipKind {
    match magic {
        0xFFF0_C101 => ChipKind::Esp8266,
        0x0000_1234 => ChipKind::Esp32S3,   // example; verify against Espressif source
        other => ChipKind::Unknown(other),
    }
}
```

Espressif publishes magic values in `esptool/targets/<chip>.py` under the
`CHIP_DETECT_MAGIC_VALUE` constant. Cross-check against the `esptool` source tree.

Also add the variant to the `ChipKind` enum and its `Display` impl if it isn't
there already.

## Step 2: Add chip-specific register constants

File: `crates/chipforge-esp/src/regs.rs`

Each chip family has its own SPI peripheral base address and, sometimes,
different OTP MAC register addresses. Add a module or a group of constants
clearly labelled with the chip name:

```rust
// ESP32-S3
pub const ESP32S3_SPI_REG_BASE: u32 = 0x6000_2000;
pub const ESP32S3_OTP_MAC0: u32 = 0x6001_A044;
```

Keep all constants in `regs.rs`; do not scatter them across other files.

## Step 3: Implement chip-specific reads in `spi.rs` / `connection.rs`

If the new chip shares the same SPI register layout and RDID sequence as the
ESP8266, no changes are needed in `spi.rs`. If the SPI peripheral base differs,
pass the base address as a parameter or add a chip-specific variant:

```rust
pub fn flash_id_at(conn: &mut Connection<impl Transport>, spi_base: u32)
    -> Result<u32> { ... }
```

For MAC reads, each chip family reads different OTP registers and may apply a
different byte-shuffle. Add a per-chip MAC extraction function if necessary.

## Step 4: Gate the new chip in `NativeBackend::connect`

File: `crates/chipforge-esp/src/backend.rs`

The `connect` method currently rejects any chip that isn't `Esp8266` in 1.0.
When adding a chip, widen the guard:

```rust
match kind {
    ChipKind::Esp8266 | ChipKind::Esp32S3 => {} // supported
    other => return Err(Error::UnsupportedChip(format!("{other} not supported"))),
}
```

Then update `chip_info` to select the right register addresses based on `kind`.

## Step 5: Add a simulator case in `Esp8266Sim` or create a new simulator

File: `crates/chipforge-esp/src/sim.rs`

If the new chip speaks the same SLIP-framed ROM protocol (all Espressif ROM
bootloaders do), you only need to update the simulator's register map:

```rust
// In Esp8266Sim::new() or a new Esp32S3Sim::new():
regs.insert(regs::CHIP_DETECT_MAGIC_REG_ADDR, 0x0000_1234); // new chip magic
regs.insert(regs::ESP32S3_OTP_MAC0, 0x...);
```

For chips with a different SPI peripheral layout, mirror the real register
addresses in the simulator's `handle_request` WRITE_REG handler so SPI commands
return plausible data.

## Step 6: Add tests

Add unit tests in `chip.rs`:

```rust
#[test]
fn esp32s3_magic_detected() {
    assert_eq!(ChipKind::from_magic(0x0000_1234), ChipKind::Esp32S3);
}
```

Add an integration test in `backend.rs` using the simulator:

```rust
#[test]
fn connect_and_chip_info_esp32s3() {
    let mut be = NativeBackend::new(Esp32S3Sim::new(), ClassicReset::default());
    be.connect().unwrap();
    let info = be.chip_info().unwrap();
    assert_eq!(info.kind, ChipKind::Esp32S3);
}
```

Run `cargo test --workspace` — all tests should pass before opening a PR.

## Checklist

- [ ] `ChipKind` variant added (enum + Display)
- [ ] `ChipKind::from_magic` arm added with verified magic value
- [ ] Register constants in `regs.rs`
- [ ] `NativeBackend::connect` guard widened
- [ ] `chip_info` uses correct register addresses for new chip
- [ ] Simulator register map updated
- [ ] Unit test for `from_magic`
- [ ] Integration test via simulator
- [ ] `cargo test --workspace` passes
- [ ] `cargo clippy --workspace` clean

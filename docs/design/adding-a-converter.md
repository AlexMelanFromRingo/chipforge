# How to add a USB-UART converter

chipforge detects the USB-UART bridge on each port by matching its USB VID and
PID. Detection drives automatic reset strategy selection and informs the user
about the converter name and maximum safe baud rate.

## Where the table lives

File: `crates/chipforge-core/src/converter.rs`

```rust
const KNOWN: &[Converter] = &[
    Converter {
        name: "WCH CH340/CH341",
        vid:  0x1A86,
        pid:  0x7523,
        default_reset: ResetKind::Classic,
        max_baud: 460_800,
    },
    // ... more converters
];
```

Each row is a `Converter` struct:

```rust
pub struct Converter {
    pub name:          &'static str,
    pub vid:           u16,
    pub pid:           u16,
    pub default_reset: ResetKind,
    pub max_baud:      u32,
}
```

## Step 1: Find the VID and PID

Check the converter's datasheet, the manufacturer's driver page, or run
`chipforge ports --json` on a machine that already recognises the device to see
what VID/PID the OS reports.

Alternatively, on Linux:

```
lsusb | grep -i <converter-name>
```

On Windows: Device Manager -> USB Serial Device -> Details -> Hardware IDs.

## Step 2: Choose the reset strategy

| `ResetKind` | Description | When to use |
|---|---|---|
| `Classic` | esptool "classic" (DTR->GPIO0, RTS->EN, timing ~100 ms) | Most dev boards: CH340, CP210x, FTDI |
| `UnixTight` | Same logical sequence, tighter timing | Some Linux USB-serial drivers where Classic races |
| `UsbJtag` | Built-in USB-JTAG (ESP32-C3/S3 UART0 via internal peripheral) | Chips with integrated USB-Serial/JTAG |

If the converter appears on a standard dev board with the standard DTR->GPIO0,
RTS->EN wiring, use `Classic`. Only deviate if you have observed reset failures
with `Classic` and have a specific reason for a different sequence.

## Step 3: Choose the maximum baud rate

Use the datasheet maximum. Common values:

| Converter | Max baud |
|---|---|
| CH340G (standard) | 460,800 |
| CH9102 / CH9102F | 921,600 |
| CP2102 / CP2104 | 921,600 |
| FT232R | 921,600 |
| FT2232H | 3,000,000 |

Do not exceed the datasheet maximum — at high baud rates USB-UART bridges
commonly drop bytes or lock up on Windows.

## Step 4: Add the row

Add an entry to the `KNOWN` slice in `crates/chipforge-core/src/converter.rs`:

```rust
Converter {
    name:          "Silicon Labs CP2104",
    vid:           0x10C4,
    pid:           0xEA60,
    default_reset: ResetKind::Classic,
    max_baud:      921_600,
},
```

## Step 5: How detection feeds reset selection

`chipforge-cli` calls `list_ports()` which calls `detect_converter(vid, pid)` for
each enumerated USB serial port. If a converter is recognised, its
`default_reset` field determines which `ResetStrategy` implementation is
instantiated when `chipforge -p <PORT> info` opens the port:

```
detect_converter(vid, pid)
    -> Some(Converter { default_reset: ResetKind::Classic, .. })
    -> ClassicReset::default()
    -> NativeBackend::new(transport, ClassicReset::default())
```

If no converter is recognised, `chipforge-cli` falls back to `ClassicReset`
(the broadest compatibility). A warning is printed at `-v` verbosity.

## Step 6: Add a test

```rust
#[test]
fn detects_cp2104() {
    let c = detect_converter(0x10C4, 0xEA60).unwrap();
    assert_eq!(c.name, "Silicon Labs CP2104");
    assert_eq!(c.default_reset, ResetKind::Classic);
    assert_eq!(c.max_baud, 921_600);
}
```

Run `cargo test --workspace` before opening a PR.

## Checklist

- [ ] VID and PID verified from datasheet or `lsusb` / Device Manager
- [ ] Reset strategy chosen and justified
- [ ] Max baud from datasheet, not guessed
- [ ] Row added to `KNOWN` in `converter.rs`
- [ ] Unit test added
- [ ] `cargo test --workspace` passes
- [ ] `cargo clippy --workspace` clean

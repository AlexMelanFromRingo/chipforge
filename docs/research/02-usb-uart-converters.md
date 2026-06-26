# USB-to-UART Bridge Chips & Auto-Reset Circuit — Reference

> Research note compiled 2026-06-26 for `chipforge`. Covers bridge-chip
> identification, drivers, the auto-reset/auto-program circuit, NodeMCU V3
> converter specifics, and host-side converter detection.

---

## 1. CH340 family (WCH / Nanjing Qinheng)

Dominant low-cost bridge on cheap ESP boards (NodeMCU V3 LoLin, clones).

**Identification**
- CH340G / CH340C / CH340T / CH340N / CH341: **VID `0x1A86` / PID `0x7523`**
  (strings `USB-SERIAL CH340` / `wch.cn`).
- CH9102 / CH9102F (newer, separate family): **VID `0x1A86` / PID `0x55D4`**
  (`USB Single Serial`).

**CH340G features**
- 16-pin SOIC; USB 2.0 full-speed -> virtual COM port.
- Needs an **external 12 MHz crystal** (XI/XO). Missing/wrong crystal = no
  enumeration — the most common clone fault. CH340C/E/N integrate the oscillator.
- 5 V and 3.3 V operation. Modem-control lines (RTS#, DTR#) used for auto-reset.

**Baud:** up to ~2 Mbps; flashing at 115200 and 921600 common (some clones flaky
above ~460800).

**Drivers**
- Linux: built-in `ch341`/`ch341-uart` — works out of the box.
- macOS: built-in CH34x on recent macOS (historically unreliable); WCH driver.
- Windows: WCH `CH341SER.EXE`, usually via Windows Update.

**Quirks:** counterfeit parts with bad crystals; modem lines may toggle on
port-open causing spurious resets; cheap boards may brown out on Wi-Fi TX bursts.

**Successors:** CH340C/E (no crystal); **CH9102F** up to ~4 Mbps (3 practical),
a low-cost CP2104 rival on newer boards; on Linux the built-in driver lacks CTS
(WCH `ch343` adds it).

---

## 2. CP2102 / CP2102N (Silicon Labs)

Common on Espressif DevKits and quality boards.

- **VID `0x10C4` / PID `0xEA60`** (generic "CP210x UART Bridge", shared across
  parts unless reprogrammed).
- Fully integrated (internal oscillator + EEPROM). CP2102: 1 Mbps; CP2102N:
  3 Mbps (current recommended part).
- Drivers: Silicon Labs CP210x VCP (Win/macOS, signed); Linux in-kernel `cp210x`.
- Pros: more stable/robust, cleaner USB compliance, vendor-maintained drivers.
- Cons: pricier; shared PID means you distinguish boards by `serial_number`, not
  PID.

---

## 3. FTDI FT232RL

Classic Arduino-era bridge; less common on cheap ESP boards now.

- **VID `0x0403` / PID `0x6001`** (FT232R). FT231X=`6015`, FT2232=`6010`,
  FT232H=`6014`.
- Mature, robust, excellent signal quality, up to 3 Mbps.

**FTDIgate:** In 2014 an FTDI Windows driver detected counterfeit FT232R clones
and **overwrote their EEPROM PID to `0x0000`**, soft-bricking them; pulled after
backlash. In 2016 a later driver instead **injected "NON GENUINE DEVICE FOUND!"**
into the serial stream. Modern drivers simply refuse to load on non-genuine
chips. Relevant when a user reports "works on Linux but not Windows."

---

## 4. The auto-reset / auto-program circuit ("two-transistor trick")

**Problem.** To flash, the host must put **GPIO0** low at reset and pulse
**EN/RST (CHIP_PU)**. The only host-controllable bridge lines are **DTR** and
**RTS**. Naïvely wiring DTR/RTS straight to the pins fails because most OS serial
drivers assert **both** lines on port-open — which would force reset/bootloader
every time any program opens the port.

**Solution.** Cross-couple DTR and RTS through **two NPN transistors** (+ base
resistors, + pull-ups on EN/GPIO0). The network ensures **EN and GPIO0 are never
both pulled low when DTR and RTS are in the same state.**

Truth table (active-low signals; transistor-coupled NodeMCU/DevKit circuit):

| DTR | RTS | EN (CHIP_PU) | GPIO0 | State |
|-----|-----|--------------|-------|-------|
| 1 (high) | 1 (high) | 1 (high) | 1 (high) | **Normal run** |
| 0 (low)  | 0 (low)  | 1 (high) | 1 (high) | **Normal run** |
| 1 (high) | 0 (low)  | 0 (low)  | 1 (high) | Chip in reset |
| 0 (low)  | 1 (high) | 1 (high) | 0 (low)  | **Boot to bootloader** |

Key property: when **DTR == RTS** (both asserted, e.g. port open), EN and GPIO0
both stay high -> chip keeps running. Only the two opposite combinations drive a
pin low, and never both at once.

**esptool "Classic" sequence:** (1) DTR=1,RTS=0 -> EN low (reset); (2) DTR=0,RTS=1
-> release EN with GPIO0 low -> bootloader; (3) release.

**Capacitor on EN:** boards add a **1–10 µF cap from EN to GND** to stretch the
EN pulse so reset is reliably long. Without it (or with marginal timing)
auto-reset intermittently fails — a frequent troubleshooting item, esp. on
Windows where DTR/RTS edge timing differs.

This circuit is on NodeMCU (LoLin and Amica), Wemos D1 mini, and Espressif's own
DevKitC/WROVER-KIT.

---

## 5. NodeMCU V3 (LoLin) converter specifics

- Bridge: **CH340G** (`1A86:7523`) on the widely sold LoLin V3 "CH340 model".
  (LoLin historically also shipped CP2102 variants; Amica boards were CP2102 or
  CH340 by batch.)
- Module: ESP-12E (ESP8266EX). Flash: 4 MB / 32 Mbit. Regulator: AMS1117-3.3.
  Connector: micro-USB.
- Board is **wider/longer** (~58×32 mm) than Amica — the classic "too wide for a
  breadboard" issue. Adds **VU** (raw 5 V VBUS) + extra GND.

**Detect by VID/PID at runtime**, not by board name — chip assignment varies by
production batch.

---

## 6. Host-side converter auto-detection (Rust)

Use the **`serialport`** crate. `serialport::available_ports()` returns
`Vec<SerialPortInfo>` with `port_name` and `port_type: SerialPortType`. Match on
`SerialPortType::UsbPort(UsbPortInfo)`.

`UsbPortInfo` fields: `vid: u16`, `pid: u16`, `serial_number: Option<String>`,
`manufacturer: Option<String>`, `product: Option<String>` (newer: `interface`).

```rust
fn detect(vid: u16, pid: u16) -> &'static str {
    match (vid, pid) {
        (0x1A86, 0x7523) => "WCH CH340/CH341",
        (0x1A86, 0x55D4) => "WCH CH9102/CH9102F",
        (0x10C4, 0xEA60) => "Silicon Labs CP210x (CP2102/CP2102N)",
        (0x0403, 0x6001) => "FTDI FT232R",
        (0x0403, 0x6015) => "FTDI FT231X",
        (0x0403, 0x6014) => "FTDI FT232H",
        (0x303A, _)      => "Espressif native USB (USB-Serial-JTAG)",
        _ => "unknown",
    }
}
```

Notes:
- CP210x and FTDI share generic PIDs — distinguish boards via `serial_number`.
- Espressif S2/S3/C3 native USB uses **VID `0x303A`** (no bridge chip); reset uses
  the USB-JTAG sequence — detect and switch reset strategy.
- Field availability is platform-dependent (udev/IOKit/SetupAPI); strings may be
  `None`. Knowing the converter also lets you cap flashing baud (be conservative
  >460800 on cheap CH340G clones).

---

## Comparison table

| Chip | VID:PID | Max baud | Crystal | Linux | macOS | Windows | Notes |
|------|---------|----------|---------|-------|-------|---------|-------|
| CH340G | `1A86:7523` | ~2 Mbps | External 12 MHz | Built-in `ch341` | Built-in/WCH | WU/WCH | Cheapest; crystal fault; generic strings |
| CH340C/E/N | `1A86:7523` | ~2 Mbps | Internal | same | same | same | Drop-in, no crystal |
| CH9102F | `1A86:55D4` | ~4 Mbps | Internal | Built-in (no CTS) | WCH | WCH | CP2104 rival; newer boards |
| CP2102 | `10C4:EA60` | 1 Mbps | Internal | Built-in `cp210x` | SiLabs VCP | SiLabs VCP | Reliable; shared PID |
| CP2102N | `10C4:EA60` | 3 Mbps | Internal | Built-in `cp210x` | SiLabs VCP | SiLabs VCP | Recommended SiLabs part |
| FT232RL | `0403:6001` | 3 Mbps | Internal | Built-in `ftdi_sio` | FTDI VCP | FTDI VCP | FTDIgate clone risk |
| ESP native USB | `303A:xxxx` | n/a (CDC) | n/a | CDC-ACM | CDC | CDC | S2/S3/C3; USB-JTAG reset |

---

## Sources

- CH340 datasheet: https://www.mpja.com/download/35227cpdata.pdf
- Adafruit WCH CH34x/CH9102 driver guide: https://learn.adafruit.com/how-to-install-drivers-for-wch-usb-to-serial-chips-ch9102f-ch9102/overview
- CH9102F vs CP2104: https://www.electronics-lab.com/meet-ch9102f-a-low-cost-alternative-to-cp2104-usb-to-uart-bridge/
- Silicon Labs CP210x VCP drivers: https://www.silabs.com/software-and-tools/usb-to-uart-bridge-vcp-drivers
- DeviceHunt CP210x `10C4:EA60`: https://devicehunt.com/view/type/usb/vendor/10C4/device/EA60
- Hackaday "FTDI Drivers Break Fake Chips, Again": https://hackaday.com/2016/02/01/ftdi-drivers-break-fake-chips-again/
- Quentin Santos, "Espressif's Automatic Reset": https://qsantos.fr/2025/05/09/espressifs-automatic-reset/
- tttapa, ESP8266 Uploading: https://tttapa.github.io/ESP8266/Chap06%20-%20Uploading.html
- Charles Hallard, ESP8266 auto reset: https://hallard.me/esp8266-autoreset/
- eTechnophiles NodeMCU pinout/specs: https://www.etechnophiles.com/nodemcu-esp8266-pinout-specs-board-layout/
- Mischianti NodeMCU v3 pinout: https://mischianti.org/nodemcu-v3-high-resolution-pinout-and-specs/
- `serialport` crate / `UsbPortInfo`: https://docs.rs/serialport/latest/serialport/struct.UsbPortInfo.html

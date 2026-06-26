# NodeMCU V3 (LoLin) / ESP8266 — Hardware Reference

> Research note compiled 2026-06-26 for `chipforge`. Offsets and pin states are
> documented from Espressif and community sources; always confirm against the
> live chip (`flash_id`/`read_flash`) since clones vary.

---

## 1. The ESP8266EX SoC

| Property | Value |
|---|---|
| CPU | Tensilica **L106** 32-bit RISC, 80 MHz (up to 160 MHz) |
| RAM | ~32 KiB IRAM, 32 KiB icache, ~80 KiB user data RAM (~50 KiB heap free) |
| Internal flash | **None** — executes from **external SPI flash** via icache |
| External flash | up to 16 MB; Standard/Dual/Quad SPI; up to 80 MHz |
| Flash bus pins | GPIO6–GPIO11 dedicated to SPI flash — **not usable** as GPIO |
| Wi-Fi | 802.11 b/g/n, integrated TR switch/balun/LNA/PA |
| ADC | single 10-bit (TOUT/A0) |

No on-die program flash -> flash size, mode (DIO/QIO/DOUT) and speed are baked
into the boot image header and must match the physical chip.

### Boot mode strapping pins
Sampled at reset (EN rising) to form `boot_sel`: **GPIO15 (MSB), GPIO0, GPIO2**.
- GPIO0 — weak pull-up; LOW = ROM serial bootloader, HIGH/float = run from flash.
- GPIO2 — weak pull-up; must be HIGH/float at reset.
- GPIO15 — must be LOW for flash/UART boot; HIGH selects SDIO boot.

| GPIO15 | GPIO0 | GPIO2 | Boot mode |
|:---:|:---:|:---:|---|
| 0 | 0 | 1 | **UART0 download (esptool)** |
| 0 | 1 | 1 | **Boot from SPI flash (run app)** |
| 1 | x | x | SDIO / SD-card boot |

The ROM prints a boot banner on UART0 at **74880 baud**; `boot_mode:(x,y)` first
value = `1` for UART download, `2` for flash boot (handy diagnostic).

---

## 2. NodeMCU V3 "LoLin" board

"V3" is LoLin's marketing label (no official NodeMCU V3). Generations: V1/0.9,
"Amica" V2, LoLin "V3".

| Component | Detail |
|---|---|
| Module | ESP-12E (ESP-12F variants identical for our purposes) |
| SPI flash | typically **4 MB / 32 Mbit**, commonly Winbond **W25Q32** |
| USB-UART | **CH340G** (needs CH340 driver on some hosts) |
| Regulator | **AMS1117-3.3** LDO (often fake/relabeled on clones) |
| USB | micro-B |
| Buttons | **FLASH** (S2 -> GPIO0->GND), **RST** (S1 -> EN/RESET) |
| Size | ~58×31 mm — wider than Amica (CH340G package + extra pins) |
| Extra pins | **VU** (raw 5 V VBUS), extra GND |

### Dx -> GPIO mapping (ESP8266 Arduino core)

| NodeMCU | GPIO | Notes |
|:---:|:---:|---|
| D0 | GPIO16 | no IRQ/PWM/I²C; deep-sleep wake (wire to RST) |
| D1 | GPIO5 | I²C SCL |
| D2 | GPIO4 | I²C SDA |
| D3 | GPIO0 | **strapping / FLASH button**; LOW at boot = download |
| D4 | GPIO2 | **strapping**; must be HIGH at boot; onboard LED; TX1 |
| D5 | GPIO14 | HSPI CLK |
| D6 | GPIO12 | HSPI MISO |
| D7 | GPIO13 | HSPI MOSI |
| D8 | GPIO15 | **strapping**; must be LOW at boot; HSPI CS |
| RX | GPIO3 | UART0 RX |
| TX | GPIO1 | UART0 TX |
| A0 | ADC0 | 10-bit, on-board divider 0–3.3 V |

---

## 3. ESP8266 flash memory layout

Image starts at `0x00000`. Exact map differs by SDK era: **non-OS / RTOS SDK
2.x** put system data at the **end** of flash; **SDK 3.x+** uses a partition
table with cal data near the front.

Classic non-OS / SDK 2.x (4 MB example):

| Offset | Size | Contents |
|---|---|---|
| `0x00000` | ~4 KB | Bootloader (boot.bin / eboot) |
| app region | bulk | Application firmware (sketch / user1.bin + filesystem) |
| last 16–20 KB | — | RF init data + RF cal + system parameter area |

For 4 MB the SDK reserves the **last sectors**: `esp_init_data_default` (PHY/RF
init), an `rf_cal` 4 KB sector, and 12 KB system param. SDK 3.x places cal/init
near the front (`0x0B000`–`0x0FFFF`) and can auto-regenerate `rf_cal`.

Flash geometry: erase sector = 4 KB (`0x1000`), page = 256 B.

**Treat offsets as SDK-version dependent — detect, don't assume.**

---

## 4. Entering flash / download mode

GPIO0 LOW as EN/RESET is released (strapping GPIO15=LOW, GPIO0=LOW, GPIO2=HIGH).

**Manual:** hold FLASH (S2), press+release RST (S1), release FLASH, then flash.

**Automatic:** CH340G DTR/RTS drive the two-transistor auto-reset circuit
(**RTS -> EN/RESET**, **DTR -> GPIO0**); esptool toggles them. If a host driver
doesn't assert the lines, fall back to the manual button method. See
`02-usb-uart-converters.md` §4.

---

## 5. Common firmwares (brief)

NodeMCU Lua, MicroPython, Tasmota, ESPHome, Arduino (ESP8266 core). Tasmota and
ESPHome dominate Home-Assistant deployments.

---

## 6. Risks & cautions (drive chipforge safety design)

- **Wrong flash size erases/relocates SDK params.** On SDK 2.x the
  RF-cal/system-param sectors live at the *end*; a wrong declared size corrupts
  or orphans them -> Wi-Fi instability / boot loops. *chipforge warns when the
  declared size ≠ JEDEC detect.*
- **Back up the entire flash before writing** — RF calibration and stored config
  live in flash and are not recoverable once erased:
  `read_flash 0x0 0x400000 backup.bin`. *chipforge does this by default before
  flash/erase.*
- **`erase_flash` is the standard fix** for a non-booting device
  (`rf_cal[0] != 0x05` errors, reboot loops); SDK 3.x regenerates `rf_cal`.
- **The ESP8266 is effectively un-brickable from the host** — GPIO0-low download
  mode is in mask ROM and can't be overwritten, so you can always re-flash via
  FLASH+RST. (True bricking needs hardware damage / dead SPI flash.)
- **Match flash mode** (DIO for ESP-12 ≥4 MB; DOUT for ESP8285) or the chip
  flashes but won't boot.

---

## 7. Power / USB cautions

- **Wide board** — won't fit one standard breadboard; use two side by side.
- **USB current** — Wi-Fi TX peaks (several hundred mA) can brown out marginal
  ports/cables during flashing -> corrupt writes. Use a good cable.
- **Regulator quality** — AMS1117 often fake on clones; keep VIN ≤ ~5 V; **VU**
  is raw 5 V VBUS (unregulated).
- **Verify the real chip** (`flash_id`) for size/manufacturer — don't trust the
  silkscreen; flash chips vary between batches.

---

## Sources

- ESP8266EX datasheet: https://www.espressif.com/sites/default/files/documentation/0a-esp8266ex_datasheet_en.pdf
- tttapa, ESP8266 microcontroller (strapping/flash bus): https://tttapa.github.io/ESP8266/Chap04%20-%20Microcontroller.html
- esptool Boot Mode Selection (ESP8266): https://docs.espressif.com/projects/esptool/en/latest/esp8266/advanced-topics/boot-mode-selection.html
- Random Nerd Tutorials ESP8266 pinout: https://randomnerdtutorials.com/esp8266-pinout-reference-gpios/
- Mischianti NodeMCU v3 pinout/specs: https://mischianti.org/nodemcu-v3-high-resolution-pinout-and-specs/
- NodeMCU flashing docs (flash mode/size, rf_cal symptoms): https://nodemcu.readthedocs.io/en/latest/flash/
- ESP8266 RTOS SDK partition tables (SDK 3.x cal at 0x0B000): https://docs.espressif.com/projects/esp8266-rtos-sdk/en/latest/api-guides/partition-tables.html
- ESP-FAQ SPI flash (rf_cal sector, last-20KB layout): https://docs.espressif.com/projects/esp-faq/en/latest/software-framework/storage/spi-flash.html
- steve.fi backup/restore (read_flash 0x0 0x400000): https://steve.fi/hardware/backup-and-restore/
- Winbond W25Q32JV: https://www.winbond.com/hq/product/code-storage-flash-memory/serial-nor-flash/?__locale=en&partNo=W25Q32JV

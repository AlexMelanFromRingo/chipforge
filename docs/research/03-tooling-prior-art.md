# ESP Flashing / Dumping Tools — Feature Catalog & Prior Art

> Research note compiled 2026-06-26 for `chipforge`. Catalogs esptool.py,
> espflash, supporting crates, efuse tooling, and prior-art GUI/web flashers, to
> scope the `chipforge` feature set.
>
> Naming note: esptool v4+/v5 renamed commands/options from `_` to `-`
> (`write_flash` -> `write-flash`). Underscore forms still work with deprecation
> warnings. espflash uses hyphenated names natively.

---

## 1. esptool.py (Espressif, Python)

### Subcommands
`write-flash`, `read-flash`, `erase-flash`, `erase-region`, `read-mac`,
`flash-id`, `chip-id`, `read-flash-status`, `write-flash-status`, `read-reg`,
`write-reg`, `dump-mem`, `load-ram`, `run`, `image-info`, `elf2image`,
`merge-bin` (RAW/HEX/UF2), `verify-flash`, `get-security-info`, `version`.
(`make-image` removed in v5.)

### Key global flags
`--chip/-c`, `--port/-p`, `--baud/-b` (default 115200), `--before`
(`default-reset`/`no-reset`/`no-reset-no-sync`), `--after`
(`hard-reset` default/`no-reset`/`no-reset-stub`/`watchdog-reset`), `--no-stub`,
`--trace/-t`, `--connect-attempts`, `--flash-size/-fs` (`keep`/`detect`/`1MB`…),
`--flash-mode/-fm` (`keep`/`qio`/`qout`/`dio`/`dout`), `--flash-freq/-ff`
(`keep`/`40m`/`26m`/`20m`/`80m`), `--compress/-z` vs `--no-compress/-u`.
Env: `ESPTOOL_PORT`, `ESPTOOL_BAUD`, `ESPTOOL_CHIP`, `ESPTOOL_FS/FM/FF`.

### write-flash flags
`<addr> <file> [...]`, `--erase-all/-e`, `--compress/-z`/`--no-compress/-u`,
`--verify`, `--flash-size keep|detect`, `--encrypt`, `--force`, `--skip-flashed`,
`--diff-with`/`--trust-flash-content`.

---

## 2. espflash (esp-rs, Rust) — CLI + Library

### CLI subcommands (4.x)
`flash`, `monitor`, `board-info`, `save-image`, `write-bin`, `read-flash`,
`erase-flash`, `erase-region`, `erase-parts`, `partition-table`, `checksum-md5`,
`hold-in-reset`, `reset`, `completions`, `list-ports`.

### Key flags / config
`-L/--log-format` (`serial`/`defmt`), `-M/--monitor`, `--no-stub`, `-c/--chip`,
`--baud/-b`, `--bootloader`, `--partition-table/-T`,
`--flash-mode/--flash-size/--flash-freq`, `--before/--after`,
`--erase-parts/--erase-data-parts`. Config `espflash.toml`; env `ESPFLASH_PORT`,
`ESPFLASH_BAUD`, `MONITOR_BAUD`.

### Library API (`docs.rs/espflash` 4.x)
`espflash = { version = "4", default-features = false }` drops the `cli` module.
Modules: `flasher` (`Flasher`), `connection`, `command`, `image_format`,
`target`/`targets`.

`Flasher` methods (abbrev): `connect(connection, use_stub, verify, skip, chip,
baud)`, `connection()`/`into_connection()`, `chip()`, `change_baud()`,
`device_info() -> DeviceInfo`, `security_info() -> SecurityInfo`,
`secure_download_mode()`, `load_elf_to_ram()`, `load_image_to_flash()`,
`write_bin_to_flash(addr,data,progress)`, `write_bins_to_flash()`,
`read_flash(...)`, `read_flash_rom(...)`, `erase_flash()`,
`erase_region(offset,size)`, `flash_detect() -> Option<FlashSize>`,
`checksum_md5(addr,len) -> u128`, `disable_watchdog()`,
`verify_minimum_revision()`.

**This library is the foundation for the `chipforge` espflash backend** — connect/
flash/dump/erase/query programmatically without shelling out.

### Bundled stub loaders
Per-chip JSON stubs uploaded to RAM on connect (much faster). Source:
`espressif/esp-flasher-stub` + `esp-rs/esp-flasher-stub`. `--no-stub` disables.

---

## 3. Supporting Rust crates

- **`serialport`** — cross-platform serial I/O + enumeration; `available_ports()`,
  `SerialPort` trait, baud/parity/flow config.
- **`esp-idf-part`** — parse/generate ESP-IDF partition tables (CSV + binary).
  `PartitionTable`, `Partition`, `Type` (App/Data), `SubType`. espflash uses it.
- **Stub JSON** — fields `entry`, `text`+`text_start`, `data`+`data_start`,
  `bss_start`; `text`/`data` base64-encoded.

---

## 4. espflash serial monitor

`espflash monitor` or `flash --monitor`. **CTRL+R** resets, **CTRL+C** exits.
Log formats `serial` (default) / `defmt`. Resolves panic/backtrace addresses to
symbols via the ELF. Monitor baud separate (`MONITOR_BAUD`).

---

## 5. Security / eFuse (espefuse.py)

Read-only / safe: `summary` (all fields incl. flash-encryption & secure-boot
state), `dump`, `get-custom-mac`, `adc-info`, `check-error`. esptool
`get-security-info` reports security flags at chip level.

**Destructive (out of scope for chipforge):** `burn-efuse`, `burn-key`,
`burn-block-data` — permanent, can brick.

---

## 6. Prior art — GUI / web flashers

- **NodeMCU PyFlasher** — wxPython GUI over esptool.py; firmware/port/baud/mode/
  erase + live console. Minimal, hobbyist. *(This — or a tool like it — is the
  "sketchy little window" the user wants to replace.)*
- **Espressif Flash Download Tool** — official Windows GUI; burns `.bin`, reads
  chip/flash/eFuse; Develop + Factory (multi-channel) modes. Production-grade.
- **ESP Web Tools (ESPHome) + Improv** — browser one-click installer via Web
  Serial + manifest + optional Wi-Fi provisioning.
- **esptool-js** — Espressif's official JS port; the engine behind most web
  flashers (flash/erase/chip info via Web Serial).
- **Improv Wi-Fi** — open provisioning standard over BLE/Serial.

---

## 7. Feature-comparison & chipforge scope

| Operation | esptool.py | espflash | chipforge v1 |
|---|---|---|---|
| Write/flash binary | Yes | Yes | **Yes — core** |
| Flash ELF directly | via elf2image | Yes | Later |
| Read/dump flash to file | Yes | Yes | **Yes — core** |
| Full backup (+ metadata sidecar) | manual | manual | **Yes — safety feature** |
| Erase entire flash | Yes | Yes | **Yes** |
| Erase region | Yes | Yes | **Yes** |
| Erase named partitions | No | Yes | Later (needs partition parse) |
| Read MAC | Yes | via board-info | **Yes** |
| Chip / board info | flash-id/chip-id | board-info | **Yes** |
| Flash JEDEC id / size detect | flash-id | flash_detect | **Yes** |
| Verify flash (MD5) | verify-flash | checksum-md5 | **Yes** |
| MD5 of region | internal | checksum-md5 | **Yes** |
| Read/write arbitrary reg | Yes | No | Later (advanced) |
| Image info inspect | image-info | save-image side | **Yes (offline)** |
| Merge binaries | merge-bin | No | Later |
| Diff two dumps | No | No | **Yes (differentiator)** |
| Partition table CSV<->bin | No | Yes | Later (`esp-idf-part`) |
| Security info read | get-security-info | security_info | **Yes (read-only)** |
| eFuse summary (read-only) | espefuse.py | No | **Yes (read-only)** |
| eFuse burn (destructive) | espefuse.py | No | **No — explicitly avoid** |
| Compression over serial | Yes | Yes | **Yes (via backend)** |
| Stub loader + `--no-stub` | Yes | Yes | **Yes** |
| Reset control (before/after) | Yes | Yes | **Yes** |
| Serial monitor | No | Yes | **Yes (differentiator)** |
| List serial ports + detect converter | auto | list-ports | **Yes** |
| TUI | No | No | **Yes (differentiator, next iteration)** |
| Web/browser flashing | esptool-js | No | Out of scope |
| Improv provisioning | No | No | Out of scope / future |

**Scope:** nail the core (write, read/dump, full backup, erase full/region,
verify/MD5, board-info, MAC, reset control, port listing + converter detect, stub
+ `--no-stub`) and differentiate with a **good serial monitor**, **read-only
security/eFuse status**, **offline image-info / dump diff**, and a **TUI**. The
espflash backend builds on the `espflash` library; the native backend
reimplements the protocol (`docs/research/01-esp-rom-protocol.md`). eFuse burning,
register pokes, and web/Improv are out of scope.

---

## Sources

- esptool basic commands: https://docs.espressif.com/projects/esptool/en/latest/esp32/esptool/basic-commands.html
- esptool advanced commands: https://docs.espressif.com/projects/esptool/en/latest/esp32/esptool/advanced-commands.html
- esptool flash modes: https://docs.espressif.com/projects/esptool/en/latest/esp32/esptool/flash-modes.html
- esptool v5 release: https://github.com/espressif/esptool/releases/tag/v5.0.0
- espefuse: https://docs.espressif.com/projects/esptool/en/latest/esp32/espefuse/index.html
- espflash README: https://github.com/esp-rs/espflash/blob/main/espflash/README.md
- cargo-espflash README: https://github.com/esp-rs/espflash/blob/main/cargo-espflash/README.md
- espflash docs.rs: https://docs.rs/espflash/latest/espflash/
- espflash `Flasher`: https://docs.rs/espflash/latest/espflash/flasher/struct.Flasher.html
- espflash monitor: https://github.com/esp-rs/espflash/blob/main/espflash/src/cli/monitor/mod.rs
- esp-flasher-stub: https://github.com/espressif/esp-flasher-stub
- serialport: https://docs.rs/serialport
- esp-idf-part: https://docs.rs/esp-idf-part/latest/esp_idf_part/
- NodeMCU PyFlasher: https://github.com/marcelstoer/nodemcu-pyflasher
- Espressif Flash Download Tool: https://www.espressif.com/en/tools-type/flash-download-tools
- ESP Web Tools: https://esphome.github.io/esp-web-tools/
- esptool-js: https://github.com/espressif/esptool-js
- Improv Wi-Fi: https://www.improv-wifi.com/

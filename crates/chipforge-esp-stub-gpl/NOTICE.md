# chipforge-esp-stub-gpl — licensing notice

This crate embeds `stub/esp8266.json`, the Espressif ESP8266 flasher stub,
distributed under **GNU General Public License v2.0 or later**. The blob was
released at
https://github.com/espressif/esptool-legacy-flasher-stub/releases/tag/v1.11.1
(also shipped in esptool's `stub_flasher/1/esp8266.json`).

Because of this blob, **this crate is GPL-2.0-or-later** and is an optional,
default-off dependency of chipforge. Building chipforge WITHOUT the `stub-gpl`
feature does not include this crate and keeps the binary under chipforge's own
MIT OR Apache-2.0 terms.

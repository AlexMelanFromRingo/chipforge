//! chipforge's own ESP8266 flasher stub — MIT/Apache, no GPL.
//!
//! Mirrors `chipforge-esp-stub-gpl`'s interface so it drops into
//! `chipforge_esp::upload_stub` unchanged. The embedded `stub/esp8266.json`
//! is built from `stub-src/stub.c` by `stub-src/build.sh` (xtensa-lx106
//! toolchain). NOTE: validated on real hardware, iteratively — see
//! `docs/superpowers/specs/2026-06-26-chipforge-1.3-own-stub-design.md`.

use base64::Engine;

/// A RAM image to upload: an entry point and `(load_address, bytes)` segments.
#[derive(Debug, Clone)]
pub struct StubImage {
    pub entry: u32,
    pub segments: Vec<(u32, Vec<u8>)>,
}

const ESP8266_JSON: &str = include_str!("../stub/esp8266.json");

/// Decode the embedded own ESP8266 stub into a [`StubImage`].
pub fn esp8266_stub() -> StubImage {
    let v: serde_json::Value =
        serde_json::from_str(ESP8266_JSON).expect("embedded own esp8266 stub json is valid");
    let b64 = base64::engine::general_purpose::STANDARD;
    let entry = v["entry"].as_u64().expect("entry") as u32;
    let text_start = v["text_start"].as_u64().expect("text_start") as u32;
    let data_start = v["data_start"].as_u64().expect("data_start") as u32;
    let text = b64
        .decode(v["text"].as_str().expect("text"))
        .expect("decode text");
    let data = b64
        .decode(v["data"].as_str().expect("data"))
        .expect("decode data");
    StubImage {
        entry,
        segments: vec![(text_start, text), (data_start, data)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_own_stub() {
        let s = esp8266_stub();
        assert_eq!(s.segments.len(), 2);
        assert_eq!(s.segments[0].0, 0x4010_d000); // text_start (IRAM)
        // data_start is computed by the linker (it lands after .bss in DRAM);
        // just assert it's a sane DRAM load address, don't pin the exact value.
        assert!(s.segments[1].0 >= 0x3ffe_0000 && s.segments[1].0 < 0x4000_0000); // data_start (DRAM)
        assert!(!s.segments[0].1.is_empty());
        // entry points into the loaded text region
        assert!(s.entry >= 0x4010_d000 && s.entry < 0x4010_d000 + s.segments[0].1.len() as u32);
    }
}

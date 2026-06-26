//! Embedded Espressif ESP8266 flasher stub (GPL-2.0-or-later). Optional, off by
//! default. See NOTICE.md for provenance and licensing.

use base64::Engine;

/// A RAM image to upload to the chip: an entry point and one or more
/// `(load_address, bytes)` segments.
#[derive(Debug, Clone)]
pub struct StubImage {
    pub entry: u32,
    pub segments: Vec<(u32, Vec<u8>)>,
}

const ESP8266_JSON: &str = include_str!("../stub/esp8266.json");

/// Decode the embedded ESP8266 stub into a [`StubImage`].
pub fn esp8266_stub() -> StubImage {
    let v: serde_json::Value =
        serde_json::from_str(ESP8266_JSON).expect("embedded esp8266 stub json is valid");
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
    fn decodes_expected_esp8266_stub() {
        let s = esp8266_stub();
        assert_eq!(s.entry, 0x4010_d004);
        assert_eq!(s.segments.len(), 2);
        assert_eq!(s.segments[0].0, 0x4010_d000);
        assert_eq!(s.segments[0].1.len(), 8276);
        assert_eq!(s.segments[1].0, 0x3fff_acac);
        assert_eq!(s.segments[1].1.len(), 768);
    }
}

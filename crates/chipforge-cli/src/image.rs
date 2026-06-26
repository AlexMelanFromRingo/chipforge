use anyhow::{Result, bail};

/// Parsed ESP8266 firmware image header (first 8 bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageHeader {
    pub magic_ok: bool,
    pub segments: u8,
    pub flash_mode: &'static str,
    pub flash_size: &'static str,
    pub flash_freq: &'static str,
    pub entry: u32,
}

/// Parse the 8-byte ESP image header. Magic byte is `0xE9`.
pub fn parse_header(bytes: &[u8]) -> Result<ImageHeader> {
    if bytes.len() < 8 {
        bail!("image too small: {} bytes (need >= 8)", bytes.len());
    }
    let magic_ok = bytes[0] == 0xE9;
    let segments = bytes[1];
    let flash_mode = match bytes[2] {
        0 => "qio",
        1 => "qout",
        2 => "dio",
        3 => "dout",
        _ => "unknown",
    };
    let flash_size = match bytes[3] >> 4 {
        0x0 => "512KB",
        0x1 => "256KB",
        0x2 => "1MB",
        0x3 => "2MB",
        0x4 => "4MB",
        0x5 => "2MB-c1",
        0x6 => "4MB-c1",
        0x8 => "8MB",
        0x9 => "16MB",
        _ => "unknown",
    };
    let flash_freq = match bytes[3] & 0x0F {
        0x0 => "40m",
        0x1 => "26m",
        0x2 => "20m",
        0xf => "80m",
        _ => "unknown",
    };
    let entry = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    Ok(ImageHeader {
        magic_ok,
        segments,
        flash_mode,
        flash_size,
        flash_freq,
        entry,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_4mb_dio_image() {
        // E9, 2 segments, mode=dio(2), size/freq byte=0x40 (4MB,40m), entry=0x40100004
        let hdr = [0xE9, 0x02, 0x02, 0x40, 0x04, 0x00, 0x10, 0x40];
        let h = parse_header(&hdr).unwrap();
        assert!(h.magic_ok);
        assert_eq!(h.segments, 2);
        assert_eq!(h.flash_mode, "dio");
        assert_eq!(h.flash_size, "4MB");
        assert_eq!(h.flash_freq, "40m");
        assert_eq!(h.entry, 0x4010_0004);
    }
}

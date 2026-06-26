use std::fmt;

/// Espressif chip family, identified by the ROM chip-magic register value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipKind {
    Esp8266,
    Esp32,
    Esp32S2,
    Esp32S3,
    Esp32C3,
    Unknown(u32),
}

impl ChipKind {
    /// Map the value read from `CHIP_DETECT_MAGIC_REG_ADDR` (0x40001000).
    pub fn from_magic(magic: u32) -> ChipKind {
        match magic {
            0xFFF0_C101 => ChipKind::Esp8266,
            0x0000_0000 => ChipKind::Esp32, // placeholder; ESP32 magics added in 1.4
            other => ChipKind::Unknown(other),
        }
    }
}

impl fmt::Display for ChipKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            ChipKind::Esp8266 => "ESP8266",
            ChipKind::Esp32 => "ESP32",
            ChipKind::Esp32S2 => "ESP32-S2",
            ChipKind::Esp32S3 => "ESP32-S3",
            ChipKind::Esp32C3 => "ESP32-C3",
            ChipKind::Unknown(m) => return write!(f, "Unknown(0x{m:08X})"),
        };
        f.write_str(s)
    }
}

/// A 6-byte MAC address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mac(pub [u8; 6]);

impl fmt::Display for Mac {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let b = self.0;
        write!(
            f,
            "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
            b[0], b[1], b[2], b[3], b[4], b[5]
        )
    }
}

/// SPI flash capacity, as decoded from the RDID (0x9F) capacity byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlashSize {
    _256Kb,
    _512Kb,
    _1Mb,
    _2Mb,
    _4Mb,
    _8Mb,
    _16Mb,
}

impl FlashSize {
    /// Decode the 3rd RDID byte (capacity exponent). Covers the common values.
    pub fn from_jedec_capacity(code: u8) -> Option<FlashSize> {
        Some(match code {
            0x12 | 0x32 => FlashSize::_256Kb,
            0x13 | 0x33 => FlashSize::_512Kb,
            0x14 | 0x34 => FlashSize::_1Mb,
            0x15 | 0x35 => FlashSize::_2Mb,
            0x16 | 0x36 => FlashSize::_4Mb,
            0x17 | 0x37 => FlashSize::_8Mb,
            0x18 | 0x38 => FlashSize::_16Mb,
            _ => return None,
        })
    }
    pub fn bytes(&self) -> u32 {
        match self {
            FlashSize::_256Kb => 256 * 1024,
            FlashSize::_512Kb => 512 * 1024,
            FlashSize::_1Mb => 1024 * 1024,
            FlashSize::_2Mb => 2 * 1024 * 1024,
            FlashSize::_4Mb => 4 * 1024 * 1024,
            FlashSize::_8Mb => 8 * 1024 * 1024,
            FlashSize::_16Mb => 16 * 1024 * 1024,
        }
    }
}

impl fmt::Display for FlashSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            FlashSize::_256Kb => "256KB",
            FlashSize::_512Kb => "512KB",
            FlashSize::_1Mb => "1MB",
            FlashSize::_2Mb => "2MB",
            FlashSize::_4Mb => "4MB",
            FlashSize::_8Mb => "8MB",
            FlashSize::_16Mb => "16MB",
        };
        f.write_str(s)
    }
}

/// Everything `info`/`backup` learn about a connected device.
#[derive(Debug, Clone)]
pub struct ChipInfo {
    pub kind: ChipKind,
    pub mac: Option<Mac>,
    pub flash_size: Option<FlashSize>,
    pub flash_jedec: Option<u32>,
    pub features: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn esp8266_magic_detected() {
        assert_eq!(ChipKind::from_magic(0xFFF0_C101), ChipKind::Esp8266);
        assert!(matches!(
            ChipKind::from_magic(0xDEAD),
            ChipKind::Unknown(0xDEAD)
        ));
    }

    #[test]
    fn mac_formats_lowercase_colon() {
        assert_eq!(
            Mac([0x5c, 0xcf, 0x7f, 0x01, 0x02, 0x03]).to_string(),
            "5c:cf:7f:01:02:03"
        );
    }

    #[test]
    fn flash_size_from_w25q32() {
        // W25Q32 RDID capacity byte = 0x16 -> 4MB
        assert_eq!(FlashSize::from_jedec_capacity(0x16), Some(FlashSize::_4Mb));
        assert_eq!(FlashSize::_4Mb.bytes(), 4 * 1024 * 1024);
        assert_eq!(FlashSize::_4Mb.to_string(), "4MB");
    }
}

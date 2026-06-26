use chipforge_core::{ChipKind, FlashSize};
use espflash::flasher::FlashSize as EFlashSize;
use espflash::target::Chip;

/// espflash returns the MD5 digest as a u128; convert to the conventional
/// 16-byte big-endian digest order.
pub fn md5_u128_to_bytes(v: u128) -> [u8; 16] {
    v.to_be_bytes()
}

/// Map an espflash chip to chipforge's `ChipKind`. Variants chipforge does not
/// model yet collapse to `Unknown(0)` (the chip name is still surfaced in
/// `ChipInfo.features`).
pub fn map_chip(c: Chip) -> ChipKind {
    match c {
        Chip::Esp32 => ChipKind::Esp32,
        Chip::Esp32s2 => ChipKind::Esp32S2,
        Chip::Esp32s3 => ChipKind::Esp32S3,
        Chip::Esp32c3 => ChipKind::Esp32C3,
        _ => ChipKind::Unknown(0),
    }
}

/// Map espflash flash size to chipforge's `FlashSize` (sizes chipforge doesn't
/// model return `None`).
pub fn map_flash_size(s: EFlashSize) -> Option<FlashSize> {
    Some(match s {
        EFlashSize::_256Kb => FlashSize::_256Kb,
        EFlashSize::_512Kb => FlashSize::_512Kb,
        EFlashSize::_1Mb => FlashSize::_1Mb,
        EFlashSize::_2Mb => FlashSize::_2Mb,
        EFlashSize::_4Mb => FlashSize::_4Mb,
        EFlashSize::_8Mb => FlashSize::_8Mb,
        EFlashSize::_16Mb => FlashSize::_16Mb,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_conversion_is_big_endian() {
        assert_eq!(md5_u128_to_bytes(0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10),
            [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]);
    }

    #[test]
    fn chip_mapping_known_and_unknown() {
        assert_eq!(map_chip(Chip::Esp32), ChipKind::Esp32);
        assert_eq!(map_chip(Chip::Esp32s3), ChipKind::Esp32S3);
        assert_eq!(map_chip(Chip::Esp32c3), ChipKind::Esp32C3);
        assert_eq!(map_chip(Chip::Esp32c6), ChipKind::Unknown(0));
    }

    #[test]
    fn flash_size_mapping() {
        assert_eq!(map_flash_size(EFlashSize::_4Mb), Some(FlashSize::_4Mb));
        assert_eq!(map_flash_size(EFlashSize::_16Mb), Some(FlashSize::_16Mb));
    }
}

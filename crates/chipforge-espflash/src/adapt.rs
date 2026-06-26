use chipforge_core::{ChipKind, FlashSize};
use espflash::flasher::FlashSize as EFlashSize;
use espflash::target::{Chip, ProgressCallbacks};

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
        assert_eq!(
            md5_u128_to_bytes(0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10),
            [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]
        );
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

/// Bridges espflash's `ProgressCallbacks` to chipforge's `ProgressSink`.
/// espflash reports *absolute* `update(current)`; chipforge wants deltas.
pub struct SinkBridge<'a> {
    sink: &'a mut dyn chipforge_core::ProgressSink,
    last: usize,
}

impl<'a> SinkBridge<'a> {
    pub fn new(sink: &'a mut dyn chipforge_core::ProgressSink) -> Self {
        Self { sink, last: 0 }
    }
}

impl ProgressCallbacks for SinkBridge<'_> {
    fn init(&mut self, _addr: u32, total: usize) {
        self.last = 0;
        self.sink.start(total as u64);
    }
    fn update(&mut self, current: usize) {
        let delta = current.saturating_sub(self.last);
        self.last = current;
        self.sink.advance(delta as u64);
    }
    fn verifying(&mut self) {}
    fn finish(&mut self, _skipped: bool) {
        self.sink.finish();
    }
}

#[cfg(test)]
mod bridge_tests {
    use super::*;

    #[derive(Default)]
    struct Rec {
        started: u64,
        advanced: u64,
        finished: bool,
    }
    impl chipforge_core::ProgressSink for Rec {
        fn start(&mut self, total: u64) {
            self.started = total;
        }
        fn advance(&mut self, by: u64) {
            self.advanced += by;
        }
        fn finish(&mut self) {
            self.finished = true;
        }
    }

    #[test]
    fn bridge_forwards_absolute_to_delta() {
        let mut rec = Rec::default();
        {
            let mut b = SinkBridge::new(&mut rec);
            b.init(0, 100);
            b.update(30);
            b.update(100);
            b.finish(false);
        }
        assert_eq!(rec.started, 100);
        assert_eq!(rec.advanced, 100); // 30 + 70
        assert!(rec.finished);
    }
}

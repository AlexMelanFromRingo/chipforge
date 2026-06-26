use crate::{Result, Transport};
use std::time::Duration;

/// Enter (and leave) the ROM serial bootloader by driving DTR/RTS.
///
/// Wiring convention (dev boards): DTR -> GPIO0, RTS -> EN/CHIP_PU. Levels are
/// logical: `true` asserts the line (drives the pin low), matching pyserial.
pub trait ResetStrategy {
    fn reset_to_bootloader(&self, t: &mut dyn Transport) -> Result<()>;
    fn hard_reset(&self, t: &mut dyn Transport) -> Result<()>;
}

/// esptool "Classic" reset.
#[derive(Debug, Clone, Copy)]
pub struct ClassicReset {
    pub settle: Duration,
    pub boot: Duration,
}

impl Default for ClassicReset {
    fn default() -> Self {
        Self {
            settle: Duration::from_millis(50),
            boot: Duration::from_millis(100),
        }
    }
}

impl ResetStrategy for ClassicReset {
    fn reset_to_bootloader(&self, t: &mut dyn Transport) -> Result<()> {
        t.set_dtr(false)?; // GPIO0 high
        t.set_rts(true)?; // EN low (reset)
        std::thread::sleep(self.boot);
        t.set_dtr(true)?; // GPIO0 low
        t.set_rts(false)?; // EN high -> leaves reset with GPIO0 low = download
        std::thread::sleep(self.settle);
        t.set_dtr(false)?; // release GPIO0
        Ok(())
    }
    fn hard_reset(&self, t: &mut dyn Transport) -> Result<()> {
        t.set_rts(true)?; // EN low
        std::thread::sleep(Duration::from_millis(100));
        t.set_rts(false)?; // EN high -> run
        Ok(())
    }
}

/// esptool "Unix tight" reset — same logical effect, ordering tuned for some
/// USB-serial drivers. For 1.0 it shares Classic's line ordering.
#[derive(Debug, Clone, Copy)]
pub struct UnixTightReset {
    pub settle: Duration,
    pub boot: Duration,
}

impl Default for UnixTightReset {
    fn default() -> Self {
        Self {
            settle: Duration::from_millis(50),
            boot: Duration::from_millis(100),
        }
    }
}

impl ResetStrategy for UnixTightReset {
    fn reset_to_bootloader(&self, t: &mut dyn Transport) -> Result<()> {
        t.set_dtr(false)?;
        t.set_rts(true)?;
        std::thread::sleep(self.boot);
        t.set_dtr(true)?;
        t.set_rts(false)?;
        std::thread::sleep(self.settle);
        t.set_dtr(false)?;
        Ok(())
    }
    fn hard_reset(&self, t: &mut dyn Transport) -> Result<()> {
        t.set_rts(true)?;
        std::thread::sleep(Duration::from_millis(100));
        t.set_rts(false)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::{LineEvent, MockTransport};

    fn no_delay() -> ClassicReset {
        ClassicReset {
            settle: Duration::ZERO,
            boot: Duration::ZERO,
        }
    }

    #[test]
    fn classic_drives_lines_in_order() {
        let mut t = MockTransport::new();
        no_delay().reset_to_bootloader(&mut t).unwrap();
        assert_eq!(
            t.line_events(),
            &[
                LineEvent::Dtr(false),
                LineEvent::Rts(true),
                LineEvent::Dtr(true),
                LineEvent::Rts(false),
                LineEvent::Dtr(false),
            ]
        );
    }

    #[test]
    fn hard_reset_pulses_rts() {
        let mut t = MockTransport::new();
        no_delay().hard_reset(&mut t).unwrap();
        assert_eq!(
            t.line_events(),
            &[LineEvent::Rts(true), LineEvent::Rts(false)]
        );
    }
}

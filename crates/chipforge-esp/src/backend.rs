use crate::connection::Connection;
use crate::{regs, spi};
use chipforge_core::{
    ChipInfo, ChipKind, Error, Programmer, ProgressSink, ResetStrategy, Result, Transport,
    WriteOpts,
};
use md5::Digest;

/// The from-scratch native ESP backend (read-only in 1.0).
pub struct NativeBackend<T: Transport, R: ResetStrategy> {
    conn: Connection<T>,
    reset: R,
    kind: Option<ChipKind>,
    use_stub: bool,
    stub_loaded: bool,
}

impl<T: Transport, R: ResetStrategy> NativeBackend<T, R> {
    pub fn new(t: T, reset: R) -> Self {
        Self {
            conn: Connection::new(t),
            reset,
            kind: None,
            use_stub: false,
            stub_loaded: false,
        }
    }

    /// Enable uploading the flasher stub on connect (requires the `stub-gpl`
    /// feature at build time).
    pub fn use_stub(mut self, yes: bool) -> Self {
        self.use_stub = yes;
        self
    }
}

impl<T: Transport, R: ResetStrategy> Programmer for NativeBackend<T, R> {
    fn connect(&mut self) -> Result<()> {
        let mut synced = false;
        for _ in 0..3 {
            self.reset.reset_to_bootloader(self.conn.transport())?;
            if self.conn.sync().is_ok() {
                synced = true;
                break;
            }
        }
        if !synced {
            return Err(chipforge_core::Error::Sync);
        }
        let magic = self.conn.read_reg(regs::CHIP_DETECT_MAGIC_REG_ADDR)?;
        let kind = ChipKind::from_magic(magic);
        if !matches!(kind, ChipKind::Esp8266) {
            return Err(Error::UnsupportedChip(format!(
                "{kind} not supported by the native backend in 1.0 (ESP8266 only)"
            )));
        }
        self.kind = Some(kind);
        if self.use_stub {
            // Prefer our own MIT stub (no GPL); fall back to the GPL stub if
            // only that feature is compiled in.
            #[cfg(feature = "stub-own")]
            {
                let img = chipforge_esp_stub::esp8266_stub();
                crate::stub::upload_stub(&mut self.conn, img.entry, &img.segments)?;
                self.stub_loaded = true;
            }
            #[cfg(all(not(feature = "stub-own"), feature = "stub-gpl"))]
            {
                let img = chipforge_esp_stub_gpl::esp8266_stub();
                crate::stub::upload_stub(&mut self.conn, img.entry, &img.segments)?;
                self.stub_loaded = true;
            }
            #[cfg(all(not(feature = "stub-own"), not(feature = "stub-gpl")))]
            {
                return Err(Error::Protocol(
                    "stub requested but this build lacks a stub feature; rebuild with \
                     --features stub-own (MIT) or --features stub-gpl"
                        .into(),
                ));
            }
        }
        Ok(())
    }

    fn chip_info(&mut self) -> Result<ChipInfo> {
        let kind = self
            .kind
            .ok_or_else(|| Error::Protocol("not connected".into()))?;
        let mac = spi::read_mac(&mut self.conn).ok();
        let id = spi::flash_id(&mut self.conn)?;
        let flash_size = spi::flash_size_from_id(id);
        Ok(ChipInfo {
            kind,
            mac,
            flash_size,
            flash_jedec: Some(id),
            features: vec!["Wi-Fi".into(), "160MHz".into()],
        })
    }

    fn read_flash(&mut self, addr: u32, len: u32, sink: &mut dyn ProgressSink) -> Result<Vec<u8>> {
        if !self.stub_loaded {
            return Err(Error::Protocol(
                "reading ESP8266 flash requires the stub loader; pass --stub \
                 (build with --features stub-gpl)"
                    .into(),
            ));
        }
        crate::flash::read_flash_stub(&mut self.conn, addr, len, sink)
    }

    fn flash_md5(&mut self, addr: u32, len: u32) -> Result<[u8; 16]> {
        if !self.stub_loaded {
            return Err(Error::Protocol(
                "flash_md5 requires the stub loader (--stub)".into(),
            ));
        }
        crate::flash::flash_md5(&mut self.conn, addr, len)
    }

    fn reset_run(&mut self) -> Result<()> {
        self.reset.hard_reset(self.conn.transport())
    }

    fn write_flash(
        &mut self,
        addr: u32,
        data: &[u8],
        opts: &WriteOpts,
        sink: &mut dyn ProgressSink,
    ) -> Result<()> {
        if !self.stub_loaded {
            return Err(Error::Protocol(
                "writing ESP8266 flash requires the stub loader; pass --stub (build with --features stub-gpl)".into(),
            ));
        }
        if opts.compress {
            crate::flash::write_flash_deflate(&mut self.conn, addr, data, sink)?;
        } else {
            crate::flash::write_flash_raw(&mut self.conn, addr, data, sink)?;
        }
        // Post-write verify: device MD5 over the written region == local MD5.
        let dev = crate::flash::flash_md5(&mut self.conn, addr, data.len() as u32)?;
        let local = md5::Md5::digest(data);
        if local.as_slice() != dev {
            return Err(Error::Verify("post-write flash MD5 mismatch".into()));
        }
        if opts.reboot {
            self.reset.hard_reset(self.conn.transport())?;
        }
        Ok(())
    }

    fn erase_flash(&mut self) -> Result<()> {
        if !self.stub_loaded {
            return Err(Error::Protocol(
                "erase requires the stub loader (--stub)".into(),
            ));
        }
        crate::flash::erase_flash(&mut self.conn)
    }

    fn erase_region(&mut self, offset: u32, size: u32) -> Result<()> {
        if !self.stub_loaded {
            return Err(Error::Protocol(
                "erase requires the stub loader (--stub)".into(),
            ));
        }
        crate::flash::erase_region(&mut self.conn, offset, size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Esp8266Sim;
    use chipforge_core::{ClassicReset, FlashSize, NoopProgress};
    use std::time::Duration;

    fn backend() -> NativeBackend<Esp8266Sim, ClassicReset> {
        let reset = ClassicReset {
            settle: Duration::ZERO,
            boot: Duration::ZERO,
        };
        NativeBackend::new(Esp8266Sim::new(), reset)
    }

    #[test]
    fn connect_and_chip_info() {
        let mut be = backend();
        be.connect().unwrap();
        let info = be.chip_info().unwrap();
        assert_eq!(info.kind, ChipKind::Esp8266);
        assert_eq!(info.mac.unwrap().to_string(), "18:fe:34:ab:cd:ef");
        assert_eq!(info.flash_size, Some(FlashSize::_4Mb));
        assert_eq!(info.flash_jedec, Some(0x0016_40EF));
    }

    #[test]
    fn read_flash_reports_stub_needed() {
        let mut be = backend();
        be.connect().unwrap();
        let err = be.read_flash(0, 16, &mut NoopProgress).unwrap_err();
        assert!(err.to_string().contains("stub"));
    }

    #[test]
    #[cfg(feature = "stub-gpl")]
    fn connect_with_stub_then_read_and_verify() {
        use chipforge_core::NoopProgress;
        use md5::Digest;
        let reset = ClassicReset {
            settle: Duration::ZERO,
            boot: Duration::ZERO,
        };
        let mut be = NativeBackend::new(Esp8266Sim::new(), reset).use_stub(true);
        be.connect().unwrap();
        let data = be.read_flash(0, 0x1000, &mut NoopProgress).unwrap();
        assert_eq!(data.len(), 0x1000);
        let dev = be.flash_md5(0, 0x1000).unwrap();
        assert_eq!(md5::Md5::digest(&data).as_slice(), &dev);
    }

    #[test]
    fn read_flash_without_stub_errs() {
        use chipforge_core::NoopProgress;
        let reset = ClassicReset {
            settle: Duration::ZERO,
            boot: Duration::ZERO,
        };
        let mut be = NativeBackend::new(Esp8266Sim::new(), reset);
        be.connect().unwrap();
        assert!(be.read_flash(0, 16, &mut NoopProgress).is_err());
    }

    #[test]
    #[cfg(feature = "stub-gpl")]
    fn write_verify_and_erase_via_backend() {
        use chipforge_core::{NoopProgress, WriteOpts};
        let reset = ClassicReset {
            settle: Duration::ZERO,
            boot: Duration::ZERO,
        };
        let mut be = NativeBackend::new(Esp8266Sim::new(), reset).use_stub(true);
        be.connect().unwrap();
        let img: Vec<u8> = (0..0x1800u32).map(|i| (i % 256) as u8).collect();
        be.write_flash(
            0,
            &img,
            &WriteOpts {
                compress: true,
                reboot: false,
            },
            &mut NoopProgress,
        )
        .unwrap();
        let back = be
            .read_flash(0, img.len() as u32, &mut NoopProgress)
            .unwrap();
        assert_eq!(back, img);
        be.erase_region(0, 0x1000).unwrap();
        let erased = be.read_flash(0, 0x1000, &mut NoopProgress).unwrap();
        assert!(erased.iter().all(|&b| b == 0xFF));
    }

    #[test]
    fn write_without_stub_errs() {
        use chipforge_core::{NoopProgress, WriteOpts};
        let reset = ClassicReset {
            settle: Duration::ZERO,
            boot: Duration::ZERO,
        };
        let mut be = NativeBackend::new(Esp8266Sim::new(), reset);
        be.connect().unwrap();
        assert!(
            be.write_flash(0, &[0u8; 4], &WriteOpts::default(), &mut NoopProgress)
                .is_err()
        );
    }
}

use crate::adapt::{SinkBridge, map_chip, map_flash_size, md5_u128_to_bytes};
use chipforge_core::{ChipInfo, Error, Mac, Programmer, ProgressSink, Result, WriteOpts};
use espflash::connection::{Connection, ResetAfterOperation, ResetBeforeOperation};
use espflash::flasher::Flasher;
use md5::Digest;
use std::path::PathBuf;

/// ESP32-family backend over the espflash library.
pub struct EspflashBackend {
    port: String,
    baud: u32,
    use_stub: bool,
    flasher: Option<Flasher>,
}

impl EspflashBackend {
    pub fn new(port: String, baud: u32, use_stub: bool) -> Self {
        Self {
            port,
            baud,
            use_stub,
            flasher: None,
        }
    }

    fn flasher(&mut self) -> Result<&mut Flasher> {
        self.flasher
            .as_mut()
            .ok_or_else(|| Error::Protocol("espflash backend not connected".into()))
    }

    fn usb_info(port_name: &str) -> serialport::UsbPortInfo {
        if let Ok(ports) = serialport::available_ports() {
            for p in ports {
                if p.port_name == port_name
                    && let serialport::SerialPortType::UsbPort(u) = p.port_type
                {
                    return u;
                }
            }
        }
        serialport::UsbPortInfo {
            vid: 0,
            pid: 0,
            serial_number: None,
            manufacturer: None,
            product: None,
        }
    }
}

fn map_err(e: espflash::Error) -> Error {
    Error::Protocol(format!("espflash: {e}"))
}

/// Parse an espflash MAC address string ("xx:xx:xx:xx:xx:xx") into `Mac`.
/// Returns `None` if the format does not match (e.g. secure download mode
/// suppresses the MAC, in which case espflash returns `None` already).
fn parse_mac(s: &str) -> Option<Mac> {
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 6 {
        return None;
    }
    let mut bytes = [0u8; 6];
    for (i, part) in parts.iter().enumerate() {
        bytes[i] = u8::from_str_radix(part, 16).ok()?;
    }
    Some(Mac(bytes))
}

impl Programmer for EspflashBackend {
    fn connect(&mut self) -> Result<()> {
        let serial = serialport::new(&self.port, 115_200)
            .flow_control(serialport::FlowControl::None)
            .open_native()
            .map_err(|e| Error::Serial(format!("open {}: {e}", self.port)))?;
        let info = Self::usb_info(&self.port);
        let conn = Connection::new(
            serial,
            info,
            ResetAfterOperation::HardReset,
            ResetBeforeOperation::DefaultReset,
            self.baud,
        );
        let flasher = Flasher::connect(conn, self.use_stub, true, false, None, Some(self.baud))
            .map_err(map_err)?;
        self.flasher = Some(flasher);
        Ok(())
    }

    fn chip_info(&mut self) -> Result<ChipInfo> {
        let info = self.flasher()?.device_info().map_err(map_err)?;
        let mut features = info.features.clone();
        features.push(format!("espflash-chip:{:?}", info.chip));
        Ok(ChipInfo {
            kind: map_chip(info.chip),
            // espflash returns mac_address as Option<String> ("xx:xx:xx:xx:xx:xx");
            // chipforge_core::ChipInfo.mac is Option<Mac> ([u8;6]) — parse here.
            mac: info.mac_address.as_deref().and_then(parse_mac),
            flash_size: map_flash_size(info.flash_size),
            flash_jedec: None, // espflash DeviceInfo does not expose the raw JEDEC id
            features,
        })
    }

    fn read_flash(&mut self, addr: u32, len: u32, sink: &mut dyn ProgressSink) -> Result<Vec<u8>> {
        sink.start(len as u64);
        let tmp: PathBuf = std::env::temp_dir().join(format!(
            "chipforge-espflash-read-{}-{addr:08x}.bin",
            std::process::id()
        ));
        self.flasher()?
            .read_flash(addr, len, 0x1000, 64, tmp.clone())
            .map_err(map_err)?;
        let data = std::fs::read(&tmp)?;
        let _ = std::fs::remove_file(&tmp);
        sink.finish();
        Ok(data)
    }

    fn write_flash(
        &mut self,
        addr: u32,
        data: &[u8],
        opts: &WriteOpts,
        sink: &mut dyn ProgressSink,
    ) -> Result<()> {
        {
            let mut bridge = SinkBridge::new(sink);
            self.flasher()?
                .write_bin_to_flash(addr, data, &mut bridge)
                .map_err(map_err)?;
        }
        // Post-write verify via device MD5.
        let dev = md5_u128_to_bytes(
            self.flasher()?
                .checksum_md5(addr, data.len() as u32)
                .map_err(map_err)?,
        );
        let local: [u8; 16] = md5::Md5::digest(data).into();
        if dev != local {
            return Err(Error::Verify("espflash post-write MD5 mismatch".into()));
        }
        if opts.reboot {
            let _ = self.reset_run();
        }
        Ok(())
    }

    fn flash_md5(&mut self, addr: u32, len: u32) -> Result<[u8; 16]> {
        let v = self.flasher()?.checksum_md5(addr, len).map_err(map_err)?;
        Ok(md5_u128_to_bytes(v))
    }

    fn erase_flash(&mut self) -> Result<()> {
        self.flasher()?.erase_flash().map_err(map_err)
    }

    fn erase_region(&mut self, offset: u32, size: u32) -> Result<()> {
        self.flasher()?.erase_region(offset, size).map_err(map_err)
    }

    fn reset_run(&mut self) -> Result<()> {
        // espflash performs ResetAfterOperation::HardReset as part of its
        // operations; an explicit standalone reset is not exposed in 4.4.0's
        // stable surface, so this is a no-op. Documented as a known limitation.
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chipforge_core::NoopProgress;

    #[test]
    fn methods_error_before_connect() {
        let mut be = EspflashBackend::new("/nonexistent-port".into(), 115_200, true);
        assert!(be.chip_info().is_err());
        assert!(be.flash_md5(0, 16).is_err());
        assert!(be.read_flash(0, 16, &mut NoopProgress).is_err());
        assert!(be.erase_flash().is_err());
    }

    #[test]
    fn add_md5_import() {
        // ensure md5 Digest is in scope (used by write_flash verify)
        let _ = md5::Md5::digest(b"x");
    }
}

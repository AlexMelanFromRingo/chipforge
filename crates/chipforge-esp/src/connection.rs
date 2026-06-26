use crate::command::{encode_request, op, sync_frame};
use crate::frame::{Response, parse_response};
use crate::slip::SlipDecoder;
use chipforge_core::{Error, Result, Transport};

/// A live protocol connection over any [`Transport`].
pub struct Connection<T: Transport> {
    t: T,
    decoder: SlipDecoder,
}

impl<T: Transport> Connection<T> {
    pub fn new(t: T) -> Self {
        Self {
            t,
            decoder: SlipDecoder::new(),
        }
    }

    pub fn transport(&mut self) -> &mut T {
        &mut self.t
    }

    /// Read frames until one matches `op`, or time out.
    fn read_matching(&mut self, want_op: u8) -> Result<Response> {
        let mut buf = [0u8; 512];
        let mut idle = 0;
        // Bounded loop: enough reads for a sim (instant) and a real timeout.
        for _ in 0..2048 {
            let n = self.t.read(&mut buf)?;
            if n == 0 {
                idle += 1;
                if idle > 8 {
                    return Err(Error::Timeout);
                }
                continue;
            }
            idle = 0;
            for &b in &buf[..n] {
                if let Some(frame) = self.decoder.push(b)
                    && frame.len() >= 2
                    && frame[0] == 0x01
                    && frame[1] == want_op
                {
                    return parse_response(&frame);
                }
            }
        }
        Err(Error::Timeout)
    }

    /// SYNC with the bootloader (assumes the chip is already in download mode).
    pub fn sync(&mut self) -> Result<()> {
        for _ in 0..5 {
            self.decoder = SlipDecoder::new();
            self.t.write_all(&sync_frame())?;
            if self.read_matching(op::SYNC).is_ok() {
                // Drain any extra SYNC responses the ROM emits.
                let mut buf = [0u8; 256];
                let _ = self.t.read(&mut buf);
                return Ok(());
            }
        }
        Err(Error::Sync)
    }

    /// Send a command and return the response, checking the status byte.
    pub fn command(&mut self, op: u8, checksum: u8, data: &[u8]) -> Result<Response> {
        self.t.write_all(&encode_request(op, checksum, data))?;
        let r = self.read_matching(op)?;
        if r.status != 0 {
            return Err(Error::Protocol(format!(
                "command 0x{op:02x} failed: status={} error=0x{:02x}",
                r.status, r.error
            )));
        }
        Ok(r)
    }

    pub fn read_reg(&mut self, addr: u32) -> Result<u32> {
        let r = self.command(op::READ_REG, 0, &addr.to_le_bytes())?;
        Ok(r.value)
    }

    pub fn write_reg(&mut self, addr: u32, value: u32, mask: u32, delay_us: u32) -> Result<()> {
        let mut data = Vec::with_capacity(16);
        data.extend_from_slice(&addr.to_le_bytes());
        data.extend_from_slice(&value.to_le_bytes());
        data.extend_from_slice(&mask.to_le_bytes());
        data.extend_from_slice(&delay_us.to_le_bytes());
        self.command(op::WRITE_REG, 0, &data)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regs;
    use crate::sim::Esp8266Sim;

    #[test]
    fn sync_then_read_chip_magic() {
        let mut c = Connection::new(Esp8266Sim::new());
        c.sync().unwrap();
        let magic = c.read_reg(regs::CHIP_DETECT_MAGIC_REG_ADDR).unwrap();
        assert_eq!(magic, regs::ESP8266_MAGIC);
    }

    #[test]
    fn write_then_read_reg_roundtrips() {
        let mut c = Connection::new(Esp8266Sim::new());
        c.sync().unwrap();
        c.write_reg(regs::SPI_USR2_REG, 0x1234_5678, 0xFFFF_FFFF, 0)
            .unwrap();
        assert_eq!(c.read_reg(regs::SPI_USR2_REG).unwrap(), 0x1234_5678);
    }
}

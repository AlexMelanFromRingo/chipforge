use crate::command::{checksum, encode_request, op, sync_frame};
use crate::frame::{Response, parse_response};
use crate::slip::{SlipDecoder, slip_encode};
use chipforge_core::{Error, Result, Transport};

/// A live protocol connection over any [`Transport`].
pub struct Connection<T: Transport> {
    t: T,
    decoder: SlipDecoder,
    frame_buffer: Vec<Vec<u8>>,
}

impl<T: Transport> Connection<T> {
    pub fn new(t: T) -> Self {
        Self {
            t,
            decoder: SlipDecoder::new(),
            frame_buffer: Vec::new(),
        }
    }

    pub fn transport(&mut self) -> &mut T {
        &mut self.t
    }

    /// Return the next complete SLIP frame: buffered first, else read more and
    /// drain the whole buffer into the decoder so no already-read bytes are lost.
    fn next_frame(&mut self) -> Result<Vec<u8>> {
        self.next_frame_timed(16)
    }

    /// Return the next complete SLIP frame with a configurable idle budget.
    fn next_frame_timed(&mut self, max_idle: u32) -> Result<Vec<u8>> {
        if !self.frame_buffer.is_empty() {
            return Ok(self.frame_buffer.remove(0));
        }
        let mut buf = [0u8; 1024];
        let mut idle = 0;
        for _ in 0..1_000_000 {
            let n = self.t.read(&mut buf)?;
            if n == 0 {
                idle += 1;
                if idle > max_idle {
                    return Err(Error::Timeout);
                }
                continue;
            }
            idle = 0;
            for &b in &buf[..n] {
                if let Some(frame) = self.decoder.push(b) {
                    self.frame_buffer.push(frame);
                }
            }
            if !self.frame_buffer.is_empty() {
                return Ok(self.frame_buffer.remove(0));
            }
        }
        Err(Error::Timeout)
    }

    /// Read frames until one matches `op`, or time out.
    fn read_matching(&mut self, want_op: u8) -> Result<Response> {
        self.read_matching_timed(want_op, 16)
    }

    /// Read frames until one matches `op` with configurable idle budget, or time out.
    fn read_matching_timed(&mut self, want_op: u8, max_idle: u32) -> Result<Response> {
        for _ in 0..1_000_000 {
            let frame = self.next_frame_timed(max_idle)?;
            if frame.len() >= 2 && frame[0] == 0x01 && frame[1] == want_op {
                return parse_response(&frame);
            }
            // non-matching frame (stray): discard and keep reading
        }
        Err(Error::Timeout)
    }

    /// SYNC with the bootloader (assumes the chip is already in download mode).
    pub fn sync(&mut self) -> Result<()> {
        for _ in 0..5 {
            self.decoder = SlipDecoder::new();
            self.frame_buffer.clear();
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
        self.command_timed(op, checksum, data, 16)
    }

    /// Like [`Self::command`] but tolerates `max_idle_reads` consecutive empty
    /// reads — use for erase / flash-begin which can take tens of seconds.
    pub fn command_timed(
        &mut self,
        op: u8,
        checksum: u8,
        data: &[u8],
        max_idle_reads: u32,
    ) -> Result<Response> {
        self.t.write_all(&encode_request(op, checksum, data))?;
        let r = self.read_matching_timed(op, max_idle_reads)?;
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

    /// Begin a RAM (MEM) download.
    pub fn mem_begin(&mut self, size: u32, blocks: u32, blocksize: u32, offset: u32) -> Result<()> {
        let mut d = Vec::with_capacity(16);
        d.extend_from_slice(&size.to_le_bytes());
        d.extend_from_slice(&blocks.to_le_bytes());
        d.extend_from_slice(&blocksize.to_le_bytes());
        d.extend_from_slice(&offset.to_le_bytes());
        self.command(op::MEM_BEGIN, 0, &d)?;
        Ok(())
    }

    /// Send one RAM data block (checksummed over `data`).
    pub fn mem_block(&mut self, data: &[u8], seq: u32) -> Result<()> {
        let mut d = Vec::with_capacity(16 + data.len());
        d.extend_from_slice(&(data.len() as u32).to_le_bytes());
        d.extend_from_slice(&seq.to_le_bytes());
        d.extend_from_slice(&0u32.to_le_bytes());
        d.extend_from_slice(&0u32.to_le_bytes());
        d.extend_from_slice(data);
        self.command(op::MEM_DATA, checksum(data), &d)?;
        Ok(())
    }

    /// Finish a RAM download and jump to `entry`. Write-only: we do NOT read a
    /// response, because the stub's unsolicited OHAI may arrive first and must
    /// not be consumed here.
    pub fn mem_finish(&mut self, entry: u32) -> Result<()> {
        let stay_in_loader: u32 = if entry == 0 { 1 } else { 0 };
        let mut d = Vec::with_capacity(8);
        d.extend_from_slice(&stay_in_loader.to_le_bytes());
        d.extend_from_slice(&entry.to_le_bytes());
        self.t.write_all(&encode_request(op::MEM_END, 0, &d))?;
        Ok(())
    }

    /// Read the next complete SLIP frame, unparsed.
    pub fn read_raw_frame(&mut self) -> Result<Vec<u8>> {
        self.next_frame()
    }

    /// SLIP-frame and write raw bytes (used for the READ_FLASH ACK).
    pub fn write_raw(&mut self, bytes: &[u8]) -> Result<()> {
        self.t.write_all(&slip_encode(bytes))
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

    #[test]
    fn read_raw_frame_returns_ohai() {
        use chipforge_core::MockTransport;
        let mut t = MockTransport::new();
        t.push_readable(&slip_encode(b"OHAI"));
        let mut c = Connection::new(t);
        assert_eq!(c.read_raw_frame().unwrap(), b"OHAI".to_vec());
    }

    #[test]
    fn write_raw_slip_frames_the_bytes() {
        use chipforge_core::MockTransport;
        let mut c = Connection::new(MockTransport::new());
        c.write_raw(&1024u32.to_le_bytes()).unwrap();
        // 1024 = 0x00000400 LE = [00, 04, 00, 00]; no C0/DB bytes so no escaping.
        assert_eq!(
            c.transport().written(),
            &[0xC0, 0x00, 0x04, 0x00, 0x00, 0xC0]
        );
    }

    #[test]
    fn command_then_raw_frame_survive_single_read() {
        use crate::command::op;
        use crate::slip::slip_encode;
        use chipforge_core::MockTransport;
        // Seed ONE buffer containing: a READ_REG-style response (dir=01 op=0x0A
        // size=2 value=0x11223344 status=0 err=0) immediately followed by a raw
        // data frame b"DATA". A naive reader would lose b"DATA".
        let resp = vec![
            0x01,
            op::READ_REG,
            0x02,
            0x00,
            0x44,
            0x33,
            0x22,
            0x11,
            0x00,
            0x00,
        ];
        let mut wire = slip_encode(&resp);
        wire.extend(slip_encode(b"DATA"));
        let mut t = MockTransport::new();
        t.push_readable(&wire);
        let mut c = Connection::new(t);
        // Drive read_matching directly via a fake request: we only need the read path.
        // Use command() which writes a request (ignored by MockTransport) then reads.
        let r = c.command(op::READ_REG, 0, &0u32.to_le_bytes()).unwrap();
        assert_eq!(r.value, 0x1122_3344);
        assert_eq!(c.read_raw_frame().unwrap(), b"DATA".to_vec());
    }

    #[test]
    fn command_timed_succeeds_against_sim() {
        let mut c = Connection::new(Esp8266Sim::new());
        c.sync().unwrap();
        // a long-timeout READ_REG still works (budget just raises the ceiling)
        let v = c
            .command_timed(
                crate::command::op::READ_REG,
                0,
                &regs::CHIP_DETECT_MAGIC_REG_ADDR.to_le_bytes(),
                600,
            )
            .unwrap();
        assert_eq!(v.value, regs::ESP8266_MAGIC);
    }
}

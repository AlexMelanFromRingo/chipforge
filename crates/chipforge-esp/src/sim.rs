//! In-process ESP8266 ROM simulator used for hardware-free tests.
#![cfg(any(test, feature = "sim"))]

use crate::regs;
use crate::slip::{SlipDecoder, slip_encode};
use chipforge_core::{Result, Transport};
use flate2::read::ZlibDecoder;
use md5::Digest;
use std::collections::{HashMap, VecDeque};
use std::io::Read;

/// A fake ESP8266 ROM bootloader that speaks the serial protocol in-process.
pub struct Esp8266Sim {
    regs: HashMap<u32, u32>,
    out: VecDeque<u8>,
    decoder: SlipDecoder,
    stub_mode: bool,
    flash: Vec<u8>,
    flash_write_offset: usize,
    defl_offset: usize,
    defl_buf: Vec<u8>,
}

impl Default for Esp8266Sim {
    fn default() -> Self {
        Self::new()
    }
}

impl Esp8266Sim {
    pub fn new() -> Self {
        let mut regs = HashMap::new();
        regs.insert(regs::CHIP_DETECT_MAGIC_REG_ADDR, regs::ESP8266_MAGIC);
        // MAC -> 18:fe:34:ab:cd:ef via the mac3==0 / oui==(18,fe,34) branch
        regs.insert(regs::OTP_MAC0, 0xEF00_0000);
        regs.insert(regs::OTP_MAC1, 0x0000_ABCD);
        regs.insert(regs::OTP_MAC3, 0x0000_0000);
        let flash = (0..0x40_0000u32).map(|i| (i % 251) as u8).collect();
        Self {
            regs,
            out: VecDeque::new(),
            decoder: SlipDecoder::new(),
            stub_mode: false,
            flash,
            flash_write_offset: 0,
            defl_offset: 0,
            defl_buf: Vec::new(),
        }
    }

    /// True once the stub has been "started" (MEM_END seen).
    pub fn stub_mode(&self) -> bool {
        self.stub_mode
    }

    fn push_response(&mut self, op: u8, value: u32) {
        // ESP8266 response: dir=01, op, size=2, value, trailer status=0 err=0
        let mut pkt = vec![0x01, op];
        pkt.extend_from_slice(&2u16.to_le_bytes());
        pkt.extend_from_slice(&value.to_le_bytes());
        pkt.extend_from_slice(&[0x00, 0x00]); // status, error
        let framed = slip_encode(&pkt);
        self.out.extend(framed);
    }

    fn push_data_response(&mut self, op: u8, data: &[u8]) {
        let mut pkt = vec![0x01, op];
        pkt.extend_from_slice(&((data.len() + 2) as u16).to_le_bytes());
        pkt.extend_from_slice(&0u32.to_le_bytes()); // value
        pkt.extend_from_slice(data);
        pkt.extend_from_slice(&[0x00, 0x00]); // status, error
        let framed = slip_encode(&pkt);
        self.out.extend(framed);
    }

    fn push_raw(&mut self, bytes: &[u8]) {
        self.out.extend(slip_encode(bytes));
    }

    fn handle_request(&mut self, frame: &[u8]) {
        if frame.len() < 8 || frame[0] != 0x00 {
            return;
        }
        let op = frame[1];
        let size = u16::from_le_bytes([frame[2], frame[3]]) as usize;
        let data = if frame.len() >= 8 + size {
            &frame[8..8 + size]
        } else {
            &[]
        };
        match op {
            x if x == crate::command::op::SYNC => self.push_response(op, 0),
            x if x == crate::command::op::READ_REG => {
                if data.len() < 4 {
                    return;
                }
                let addr = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
                let val = self.regs.get(&addr).copied().unwrap_or(0);
                self.push_response(op, val);
            }
            x if x == crate::command::op::WRITE_REG => {
                if data.len() < 12 {
                    return;
                }
                let addr = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
                let val = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
                let mask = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
                let old = self.regs.get(&addr).copied().unwrap_or(0);
                self.regs.insert(addr, (old & !mask) | (val & mask));
                if addr == regs::SPI_CMD_REG && (val & regs::SPI_CMD_USR) != 0 {
                    let cmd =
                        (self.regs.get(&regs::SPI_USR2_REG).copied().unwrap_or(0) & 0xFF) as u8;
                    if cmd == regs::FLASH_CMD_RDID {
                        self.regs.insert(regs::SPI_W0_REG, 0x0016_40EF);
                    }
                    self.regs.insert(regs::SPI_CMD_REG, 0);
                }
                self.push_response(op, 0);
            }
            x if x == crate::command::op::MEM_BEGIN => self.push_response(op, 0),
            x if x == crate::command::op::MEM_DATA => self.push_response(op, 0),
            x if x == crate::command::op::MEM_END => {
                self.push_response(op, 0);
                self.stub_mode = true;
                self.push_raw(b"OHAI");
            }
            x if x == crate::command::op::SPI_FLASH_MD5 => {
                if data.len() < 8 {
                    return;
                }
                let addr = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
                let size = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
                let end = (addr + size).min(self.flash.len());
                let digest = md5::Md5::digest(&self.flash[addr.min(self.flash.len())..end]);
                self.push_data_response(op, &digest);
            }
            x if x == crate::command::op::READ_FLASH => {
                if !self.stub_mode || data.len() < 16 {
                    return;
                }
                let offset = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
                let size = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
                let packet = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
                self.push_response(op, 0); // status response
                let end = (offset + size).min(self.flash.len());
                let region: Vec<u8> = self.flash[offset.min(self.flash.len())..end].to_vec();
                for chunk in region.chunks(packet.max(1)) {
                    self.push_raw(chunk);
                }
                let digest = md5::Md5::digest(&region);
                self.push_raw(&digest);
            }
            x if x == crate::command::op::FLASH_BEGIN => {
                if data.len() >= 16 {
                    self.flash_write_offset =
                        u32::from_le_bytes([data[12], data[13], data[14], data[15]]) as usize;
                }
                self.push_response(op, 0);
            }
            x if x == crate::command::op::FLASH_DATA => {
                if data.len() >= 16 {
                    let seq = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
                    let payload = &data[16..];
                    let tgt = self.flash_write_offset + seq * regs::FLASH_WRITE_SIZE as usize;
                    let end = (tgt + payload.len()).min(self.flash.len());
                    if tgt < self.flash.len() {
                        self.flash[tgt..end].copy_from_slice(&payload[..end - tgt]);
                    }
                }
                self.push_response(op, 0);
            }
            x if x == crate::command::op::FLASH_END => self.push_response(op, 0),
            x if x == crate::command::op::FLASH_DEFL_BEGIN => {
                if data.len() >= 16 {
                    self.defl_offset =
                        u32::from_le_bytes([data[12], data[13], data[14], data[15]]) as usize;
                }
                self.defl_buf.clear();
                self.push_response(op, 0);
            }
            x if x == crate::command::op::FLASH_DEFL_DATA => {
                if data.len() >= 16 {
                    self.defl_buf.extend_from_slice(&data[16..]);
                }
                self.push_response(op, 0);
            }
            x if x == crate::command::op::FLASH_DEFL_END => {
                let mut out = Vec::new();
                let mut dec = ZlibDecoder::new(&self.defl_buf[..]);
                dec.read_to_end(&mut out)
                    .expect("FLASH_DEFL_END: decompression failed");
                let tgt = self.defl_offset;
                let end = (tgt + out.len()).min(self.flash.len());
                if tgt < self.flash.len() {
                    self.flash[tgt..end].copy_from_slice(&out[..end - tgt]);
                }
                self.push_response(op, 0);
            }
            x if x == crate::command::op::ERASE_FLASH => {
                for b in self.flash.iter_mut() {
                    *b = 0xFF;
                }
                self.push_response(op, 0);
            }
            x if x == crate::command::op::ERASE_REGION => {
                if data.len() >= 8 {
                    let off = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
                    let sz = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
                    let end = (off + sz).min(self.flash.len());
                    if off < self.flash.len() {
                        for b in &mut self.flash[off..end] {
                            *b = 0xFF;
                        }
                    }
                }
                self.push_response(op, 0);
            }
            _ => {}
        }
    }
}

impl Transport for Esp8266Sim {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        let mut n = 0;
        while n < buf.len() {
            match self.out.pop_front() {
                Some(b) => {
                    buf[n] = b;
                    n += 1;
                }
                None => break,
            }
        }
        Ok(n)
    }
    fn write_all(&mut self, data: &[u8]) -> Result<()> {
        for &b in data {
            if let Some(frame) = self.decoder.push(b) {
                self.handle_request(&frame);
            }
        }
        Ok(())
    }
    fn set_dtr(&mut self, _level: bool) -> Result<()> {
        Ok(())
    }
    fn set_rts(&mut self, _level: bool) -> Result<()> {
        Ok(())
    }
    fn set_baud(&mut self, _baud: u32) -> Result<()> {
        Ok(())
    }
    fn flush_input(&mut self) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{encode_request, op};
    use crate::frame::parse_response;
    use crate::slip::SlipDecoder;

    fn one_response(sim: &mut Esp8266Sim, op_expect: u8) -> crate::frame::Response {
        let mut dec = SlipDecoder::new();
        let mut buf = [0u8; 64];
        loop {
            let n = sim.read(&mut buf).unwrap();
            assert!(n > 0, "sim produced no response");
            for &b in &buf[..n] {
                if let Some(f) = dec.push(b)
                    && f[1] == op_expect
                {
                    return parse_response(&f).unwrap();
                }
            }
        }
    }

    #[test]
    fn read_reg_returns_chip_magic() {
        let mut sim = Esp8266Sim::new();
        let req = encode_request(
            op::READ_REG,
            0,
            &regs::CHIP_DETECT_MAGIC_REG_ADDR.to_le_bytes(),
        );
        sim.write_all(&req).unwrap();
        let r = one_response(&mut sim, op::READ_REG);
        assert_eq!(r.value, regs::ESP8266_MAGIC);
    }

    #[test]
    fn mem_end_emits_ohai_and_enters_stub_mode() {
        let mut sim = Esp8266Sim::new();
        // MEM_END request (payload: stay=0, entry=0x4010d004)
        let mut d = Vec::new();
        d.extend_from_slice(&0u32.to_le_bytes());
        d.extend_from_slice(&0x4010_d004u32.to_le_bytes());
        sim.write_all(&encode_request(op::MEM_END, 0, &d)).unwrap();
        // First frame is the MEM_END response; then a raw OHAI frame.
        let mut dec = SlipDecoder::new();
        let mut frames = Vec::new();
        let mut buf = [0u8; 64];
        loop {
            let n = sim.read(&mut buf).unwrap();
            if n == 0 {
                break;
            }
            for &b in &buf[..n] {
                if let Some(f) = dec.push(b) {
                    frames.push(f);
                }
            }
        }
        assert!(frames.iter().any(|f| f == b"OHAI"));
        assert!(sim.stub_mode());
    }

    fn drain(sim: &mut Esp8266Sim) {
        let mut buf = [0u8; 256];
        while sim.read(&mut buf).unwrap() > 0 {}
    }

    fn read_one(sim: &mut Esp8266Sim, want: u8) -> crate::frame::Response {
        let mut dec = SlipDecoder::new();
        let mut buf = [0u8; 256];
        loop {
            let n = sim.read(&mut buf).unwrap();
            assert!(n > 0, "no response");
            for &b in &buf[..n] {
                if let Some(f) = dec.push(b)
                    && f.len() >= 2
                    && f[0] == 0x01
                    && f[1] == want
                {
                    return crate::frame::parse_response(&f).unwrap();
                }
            }
        }
    }

    #[test]
    fn erase_region_sets_ff_and_md5_reflects_it() {
        let mut sim = Esp8266Sim::new();
        // enter stub mode so flash ops are honored
        let mut d = Vec::new();
        d.extend_from_slice(&0u32.to_le_bytes());
        d.extend_from_slice(&0x4010_d004u32.to_le_bytes());
        sim.write_all(&encode_request(op::MEM_END, 0, &d)).unwrap();
        drain(&mut sim);
        // ERASE_REGION offset=0, size=0x1000
        let mut e = Vec::new();
        e.extend_from_slice(&0u32.to_le_bytes());
        e.extend_from_slice(&0x1000u32.to_le_bytes());
        sim.write_all(&encode_request(op::ERASE_REGION, 0, &e))
            .unwrap();
        drain(&mut sim);
        // SPI_FLASH_MD5 over [0,0x1000) must equal md5 of 0xFF*0x1000
        let mut m = Vec::new();
        m.extend_from_slice(&0u32.to_le_bytes());
        m.extend_from_slice(&0x1000u32.to_le_bytes());
        m.extend_from_slice(&0u32.to_le_bytes());
        m.extend_from_slice(&0u32.to_le_bytes());
        sim.write_all(&encode_request(op::SPI_FLASH_MD5, 0, &m))
            .unwrap();
        let resp = read_one(&mut sim, op::SPI_FLASH_MD5);
        let expected = md5::Md5::digest(vec![0xFFu8; 0x1000]);
        assert_eq!(resp.data.as_slice(), expected.as_slice());
    }
}

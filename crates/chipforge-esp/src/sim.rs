//! In-process ESP8266 ROM simulator used for hardware-free tests.
#![cfg(any(test, feature = "sim"))]

use crate::regs;
use crate::slip::{SlipDecoder, slip_encode};
use chipforge_core::{Result, Transport};
use std::collections::{HashMap, VecDeque};

/// A fake ESP8266 ROM bootloader that speaks the serial protocol in-process.
pub struct Esp8266Sim {
    regs: HashMap<u32, u32>,
    out: VecDeque<u8>,
    decoder: SlipDecoder,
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
        Self {
            regs,
            out: VecDeque::new(),
            decoder: SlipDecoder::new(),
        }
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
                let addr = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
                let val = self.regs.get(&addr).copied().unwrap_or(0);
                self.push_response(op, val);
            }
            x if x == crate::command::op::WRITE_REG => {
                let addr = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
                let val = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
                let mask = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
                let old = self.regs.get(&addr).copied().unwrap_or(0);
                self.regs.insert(addr, (old & !mask) | (val & mask));
                // On SPI command trigger, execute the pending spiflash command.
                if addr == regs::SPI_CMD_REG && (val & regs::SPI_CMD_USR) != 0 {
                    let cmd =
                        (self.regs.get(&regs::SPI_USR2_REG).copied().unwrap_or(0) & 0xFF) as u8;
                    if cmd == regs::FLASH_CMD_RDID {
                        // W25Q32: manufacturer 0xEF, memtype 0x40, capacity 0x16
                        self.regs.insert(regs::SPI_W0_REG, 0x0016_40EF);
                    }
                    // Mark the command complete so the poll (CMD & USR == 0) passes.
                    self.regs.insert(regs::SPI_CMD_REG, 0);
                }
                self.push_response(op, 0);
            }
            _ => { /* unknown op: stay silent */ }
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
}

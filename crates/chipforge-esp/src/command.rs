use crate::slip::slip_encode;

/// Command opcodes used by the 1.0 read-only path.
pub mod op {
    pub const SYNC: u8 = 0x08;
    pub const WRITE_REG: u8 = 0x09;
    pub const READ_REG: u8 = 0x0A;
    pub const MEM_BEGIN: u8 = 0x05;
    pub const MEM_END: u8 = 0x06;
    pub const MEM_DATA: u8 = 0x07;
    pub const FLASH_BEGIN: u8 = 0x02;
    pub const FLASH_DATA: u8 = 0x03;
    pub const FLASH_END: u8 = 0x04;
    pub const FLASH_DEFL_BEGIN: u8 = 0x10;
    pub const FLASH_DEFL_DATA: u8 = 0x11;
    pub const FLASH_DEFL_END: u8 = 0x12;
    pub const SPI_FLASH_MD5: u8 = 0x13;
    pub const ERASE_FLASH: u8 = 0xD0;
    pub const ERASE_REGION: u8 = 0xD1;
    pub const READ_FLASH: u8 = 0xD2;
}

/// Seed for the ESP command-data checksum.
pub const CHECKSUM_MAGIC: u8 = 0xEF;

/// XOR checksum of `data`, seeded with `CHECKSUM_MAGIC`.
pub fn checksum(data: &[u8]) -> u8 {
    data.iter().fold(CHECKSUM_MAGIC, |acc, &b| acc ^ b)
}

/// Build an (unframed) 8-byte request header + data, then SLIP-frame it.
pub fn encode_request(op: u8, checksum_val: u8, data: &[u8]) -> Vec<u8> {
    let mut pkt = Vec::with_capacity(8 + data.len());
    pkt.push(0x00); // direction: request
    pkt.push(op);
    pkt.extend_from_slice(&(data.len() as u16).to_le_bytes());
    pkt.extend_from_slice(&(checksum_val as u32).to_le_bytes());
    pkt.extend_from_slice(data);
    slip_encode(&pkt)
}

/// The SYNC request frame: payload `07 07 12 20` + 32 x `0x55`.
pub fn sync_frame() -> Vec<u8> {
    let mut payload = vec![0x07, 0x07, 0x12, 0x20];
    payload.extend(std::iter::repeat_n(0x55, 32));
    encode_request(op::SYNC, 0, &payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_of_empty_is_magic() {
        assert_eq!(checksum(&[]), 0xEF);
    }

    #[test]
    fn checksum_xors_bytes() {
        assert_eq!(checksum(&[0x01, 0x02]), 0xEF ^ 0x01 ^ 0x02);
    }

    #[test]
    fn sync_frame_matches_reference_bytes() {
        // Reference (docs/research/01 §4): C0 00 08 24 00 00 00 00 00 07 07 12 20 55x32 C0
        let f = sync_frame();
        let mut expected = vec![
            0xC0, 0x00, 0x08, 0x24, 0x00, 0x00, 0x00, 0x00, 0x00, 0x07, 0x07, 0x12, 0x20,
        ];
        expected.extend(std::iter::repeat_n(0x55, 32));
        expected.push(0xC0);
        assert_eq!(f, expected);
    }

    #[test]
    fn read_reg_request_header_is_well_formed() {
        // READ_REG with a 4-byte address payload, checksum 0
        let addr = 0x4000_1000u32;
        let frame = encode_request(op::READ_REG, 0, &addr.to_le_bytes());
        // Strip SLIP delimiters and check header fields.
        assert_eq!(frame[0], 0xC0);
        assert_eq!(frame[1], 0x00); // dir
        assert_eq!(frame[2], 0x0A); // READ_REG
        assert_eq!([frame[3], frame[4]], [0x04, 0x00]); // len = 4 LE
    }
}

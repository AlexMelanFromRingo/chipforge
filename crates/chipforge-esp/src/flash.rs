use crate::command::{checksum, op};
use crate::connection::Connection;
use crate::regs;
use chipforge_core::{Error, ProgressSink, Result, Transport};
use md5::{Digest, Md5};

/// Read `size` bytes of flash from `offset` using the stub's fast READ_FLASH
/// streaming protocol, verifying the device's trailing MD5.
pub fn read_flash_stub<T: Transport>(
    conn: &mut Connection<T>,
    offset: u32,
    size: u32,
    sink: &mut dyn ProgressSink,
) -> Result<Vec<u8>> {
    let packet = regs::FLASH_SECTOR_SIZE;
    let mut payload = Vec::with_capacity(16);
    payload.extend_from_slice(&offset.to_le_bytes());
    payload.extend_from_slice(&size.to_le_bytes());
    payload.extend_from_slice(&packet.to_le_bytes());
    payload.extend_from_slice(&64u32.to_le_bytes());
    conn.command(op::READ_FLASH, 0, &payload)?; // status response

    sink.start(size as u64);
    let mut data: Vec<u8> = Vec::with_capacity(size as usize);
    while (data.len() as u32) < size {
        let frame = conn.read_raw_frame()?;
        let remaining = size as usize - data.len();
        if frame.len() < packet as usize && frame.len() < remaining {
            return Err(Error::Protocol(format!(
                "short READ_FLASH frame: {} bytes (remaining {remaining})",
                frame.len()
            )));
        }
        data.extend_from_slice(&frame);
        sink.advance(frame.len() as u64);
        conn.write_raw(&(data.len() as u32).to_le_bytes())?; // SLIP-framed ACK
    }
    sink.finish();
    data.truncate(size as usize);

    let digest = conn.read_raw_frame()?;
    if digest.len() != 16 {
        return Err(Error::Protocol(format!(
            "expected 16-byte MD5, got {}",
            digest.len()
        )));
    }
    let computed = Md5::digest(&data);
    if computed.as_slice() != digest.as_slice() {
        return Err(Error::Verify("READ_FLASH device MD5 mismatch".into()));
    }
    Ok(data)
}

/// Ask the device (stub) for the MD5 of a flash region (SPI_FLASH_MD5).
pub fn flash_md5<T: Transport>(conn: &mut Connection<T>, addr: u32, size: u32) -> Result<[u8; 16]> {
    let mut payload = Vec::with_capacity(16);
    payload.extend_from_slice(&addr.to_le_bytes());
    payload.extend_from_slice(&size.to_le_bytes());
    payload.extend_from_slice(&0u32.to_le_bytes());
    payload.extend_from_slice(&0u32.to_le_bytes());
    let r = conn.command(op::SPI_FLASH_MD5, 0, &payload)?;
    if r.data.len() != 16 {
        return Err(Error::Protocol(format!(
            "SPI_FLASH_MD5 response len {}",
            r.data.len()
        )));
    }
    let mut out = [0u8; 16];
    out.copy_from_slice(&r.data);
    Ok(out)
}

/// Whole-chip erase (stub). Long timeout — chip erase can take tens of seconds.
pub fn erase_flash<T: Transport>(conn: &mut Connection<T>) -> Result<()> {
    conn.command_timed(op::ERASE_FLASH, 0, &[], 600)?;
    Ok(())
}

/// Erase a 4 KB-aligned region (stub).
pub fn erase_region<T: Transport>(conn: &mut Connection<T>, offset: u32, size: u32) -> Result<()> {
    if !offset.is_multiple_of(regs::FLASH_SECTOR_SIZE)
        || !size.is_multiple_of(regs::FLASH_SECTOR_SIZE)
    {
        return Err(Error::Protocol(format!(
            "erase region must be {}-byte aligned (offset 0x{offset:x}, size 0x{size:x})",
            regs::FLASH_SECTOR_SIZE
        )));
    }
    let mut p = Vec::with_capacity(8);
    p.extend_from_slice(&offset.to_le_bytes());
    p.extend_from_slice(&size.to_le_bytes());
    conn.command_timed(op::ERASE_REGION, 0, &p, 300)?;
    Ok(())
}

/// Zlib-compress an image (level 9), matching esptool's deflate write input.
pub fn compress_image(data: &[u8]) -> Vec<u8> {
    use flate2::Compression;
    use flate2::write::ZlibEncoder;
    use std::io::Write;
    let mut e = ZlibEncoder::new(Vec::new(), Compression::new(9));
    e.write_all(data).expect("zlib write");
    e.finish().expect("zlib finish")
}

fn data_packet(chunk: &[u8], seq: u32) -> Vec<u8> {
    let mut d = Vec::with_capacity(16 + chunk.len());
    d.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
    d.extend_from_slice(&seq.to_le_bytes());
    d.extend_from_slice(&0u32.to_le_bytes());
    d.extend_from_slice(&0u32.to_le_bytes());
    d.extend_from_slice(chunk);
    d
}

/// Write `data` to flash at `offset` (uncompressed). Stays in the loader after.
pub fn write_flash_raw<T: Transport>(
    conn: &mut Connection<T>,
    offset: u32,
    data: &[u8],
    sink: &mut dyn ProgressSink,
) -> Result<()> {
    let size = data.len() as u32;
    let blocks = size.div_ceil(regs::FLASH_WRITE_SIZE);
    let mut p = Vec::with_capacity(20);
    p.extend_from_slice(&size.to_le_bytes());
    p.extend_from_slice(&blocks.to_le_bytes());
    p.extend_from_slice(&regs::FLASH_WRITE_SIZE.to_le_bytes());
    p.extend_from_slice(&offset.to_le_bytes());
    p.extend_from_slice(&0u32.to_le_bytes()); // encrypted flag (stub expects the word)
    conn.command_timed(op::FLASH_BEGIN, 0, &p, 300)?;
    sink.start(size as u64);
    for (seq, chunk) in data.chunks(regs::FLASH_WRITE_SIZE as usize).enumerate() {
        conn.command(
            op::FLASH_DATA,
            checksum(chunk),
            &data_packet(chunk, seq as u32),
        )?;
        sink.advance(chunk.len() as u64);
    }
    sink.finish();
    conn.command(op::FLASH_END, 0, &1u32.to_le_bytes())?; // int(!reboot)=1 => stay
    Ok(())
}

/// Write `data` to flash at `offset` using deflate compression. Stays in loader.
pub fn write_flash_deflate<T: Transport>(
    conn: &mut Connection<T>,
    offset: u32,
    data: &[u8],
    sink: &mut dyn ProgressSink,
) -> Result<()> {
    let size = data.len() as u32;
    let comp = compress_image(data);
    let blocks = (comp.len() as u32).div_ceil(regs::FLASH_WRITE_SIZE);
    let mut p = Vec::with_capacity(20);
    p.extend_from_slice(&size.to_le_bytes()); // uncompressed size (stub)
    p.extend_from_slice(&blocks.to_le_bytes());
    p.extend_from_slice(&regs::FLASH_WRITE_SIZE.to_le_bytes());
    p.extend_from_slice(&offset.to_le_bytes());
    p.extend_from_slice(&0u32.to_le_bytes());
    conn.command_timed(op::FLASH_DEFL_BEGIN, 0, &p, 300)?;
    sink.start(comp.len() as u64);
    for (seq, chunk) in comp.chunks(regs::FLASH_WRITE_SIZE as usize).enumerate() {
        conn.command(
            op::FLASH_DEFL_DATA,
            checksum(chunk),
            &data_packet(chunk, seq as u32),
        )?;
        sink.advance(chunk.len() as u64);
    }
    sink.finish();
    conn.command(op::FLASH_DEFL_END, 0, &1u32.to_le_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::Connection;
    use crate::sim::Esp8266Sim;
    use crate::stub::upload_stub;
    use chipforge_core::NoopProgress;

    fn stubbed() -> Connection<Esp8266Sim> {
        let mut c = Connection::new(Esp8266Sim::new());
        c.sync().unwrap();
        upload_stub(
            &mut c,
            0x4010_d004,
            &[(0x4010_d000, vec![0; 8]), (0x3fff_acac, vec![0; 8])],
        )
        .unwrap();
        c
    }

    #[test]
    fn reads_region_and_verifies_md5() {
        let mut c = stubbed();
        // sim flash pattern is (i % 251); read [0x10, 0x10+0x2010) crossing a packet
        let off = 0x10u32;
        let len = 0x2010u32;
        let data = read_flash_stub(&mut c, off, len, &mut NoopProgress).unwrap();
        assert_eq!(data.len() as u32, len);
        let expected: Vec<u8> = (off..off + len).map(|i| (i % 251) as u8).collect();
        assert_eq!(data, expected);
    }

    #[test]
    fn flash_md5_matches_read() {
        let mut c = stubbed();
        let len = 0x1000u32;
        let data = read_flash_stub(&mut c, 0, len, &mut NoopProgress).unwrap();
        let dev = flash_md5(&mut c, 0, len).unwrap();
        assert_eq!(Md5::digest(&data).as_slice(), &dev);
    }

    #[test]
    fn erase_region_then_read_is_ff() {
        let mut c = stubbed();
        erase_region(&mut c, 0, 0x1000).unwrap();
        let data = read_flash_stub(&mut c, 0, 0x1000, &mut NoopProgress).unwrap();
        assert!(data.iter().all(|&b| b == 0xFF));
    }

    #[test]
    fn erase_region_rejects_unaligned() {
        let mut c = stubbed();
        assert!(erase_region(&mut c, 1, 0x1000).is_err());
        assert!(erase_region(&mut c, 0, 0x800).is_err());
    }

    #[test]
    fn raw_write_then_read_roundtrips_and_verifies() {
        let mut c = stubbed();
        let payload: Vec<u8> = (0..0x1010u32).map(|i| (i * 7 % 256) as u8).collect();
        write_flash_raw(&mut c, 0, &payload, &mut NoopProgress).unwrap();
        let back = read_flash_stub(&mut c, 0, payload.len() as u32, &mut NoopProgress).unwrap();
        assert_eq!(back, payload);
        let dev = flash_md5(&mut c, 0, payload.len() as u32).unwrap();
        assert_eq!(md5::Md5::digest(&payload).as_slice(), &dev);
    }

    #[test]
    fn deflate_write_then_read_roundtrips() {
        let mut c = stubbed();
        // compressible payload (lots of repetition) crossing block boundaries
        let payload: Vec<u8> = std::iter::repeat(b"chipforge".iter().copied())
            .flatten()
            .take(0x2005)
            .collect();
        write_flash_deflate(&mut c, 0x1000, &payload, &mut NoopProgress).unwrap();
        let back =
            read_flash_stub(&mut c, 0x1000, payload.len() as u32, &mut NoopProgress).unwrap();
        assert_eq!(back, payload);
    }
}

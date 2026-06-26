use crate::connection::Connection;
use crate::regs;
use chipforge_core::{Error, Result, Transport};

/// Upload a RAM image (the flasher stub) and wait for its `OHAI` greeting.
pub fn upload_stub<T: Transport>(
    conn: &mut Connection<T>,
    entry: u32,
    segments: &[(u32, Vec<u8>)],
) -> Result<()> {
    for (addr, data) in segments {
        let len = data.len() as u32;
        let blocks = len.div_ceil(regs::ESP_RAM_BLOCK);
        conn.mem_begin(len, blocks, regs::ESP_RAM_BLOCK, *addr)?;
        for (seq, chunk) in data.chunks(regs::ESP_RAM_BLOCK as usize).enumerate() {
            conn.mem_block(chunk, seq as u32)?;
        }
    }
    conn.mem_finish(entry)?;
    // Skip any stray MEM_END response; accept the stub's OHAI.
    for _ in 0..8 {
        if conn.read_raw_frame()? == b"OHAI" {
            return Ok(());
        }
    }
    Err(Error::Protocol("stub did not greet with OHAI".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::Connection;
    use crate::sim::Esp8266Sim;

    #[test]
    fn uploads_and_gets_ohai() {
        let mut c = Connection::new(Esp8266Sim::new());
        c.sync().unwrap();
        // A tiny fake stub: two small segments + an entry. The sim accepts any
        // MEM_* and replies OHAI on MEM_END.
        let segments = vec![
            (0x4010_d000u32, vec![0xAA; 16]),
            (0x3fff_acacu32, vec![0xBB; 8]),
        ];
        upload_stub(&mut c, 0x4010_d004, &segments).unwrap();
    }
}

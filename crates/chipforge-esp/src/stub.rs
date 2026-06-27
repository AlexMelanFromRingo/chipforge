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
        // ESP8266 IRAM/DRAM is written by the ROM loader in 32-bit words; a
        // mem_block whose length is not a multiple of 4 makes the ROM handler
        // hang (no response -> timeout) before the stub ever runs. esptool only
        // avoids this because its stub sections happen to be word-aligned. Pad
        // each segment up to a 4-byte boundary with zeros so any blob is safe.
        let mut data = data.clone();
        while data.len() % 4 != 0 {
            data.push(0);
        }
        let len = data.len() as u32;
        let blocks = len.div_ceil(regs::ESP_RAM_BLOCK);
        conn.mem_begin(len, blocks, regs::ESP_RAM_BLOCK, *addr)?;
        for (seq, chunk) in data.chunks(regs::ESP_RAM_BLOCK as usize).enumerate() {
            conn.mem_block(chunk, seq as u32)?;
        }
    }
    conn.mem_finish(entry)?;
    // Wait for the stub's unsolicited OHAI. Read RAW bytes (bypassing the SLIP
    // decoder) so that if the stub emits non-framed garbage we can still see it —
    // a plain "timed out" hides whether the stub produced any output at all.
    let mut captured: Vec<u8> = Vec::new();
    let mut buf = [0u8; 1024];
    let mut idle = 0;
    for _ in 0..1_000_000 {
        let n = conn.transport().read(&mut buf)?;
        if n == 0 {
            idle += 1;
            if idle > 48 {
                break;
            }
            continue;
        }
        idle = 0;
        captured.extend_from_slice(&buf[..n]);
        if captured.windows(4).any(|w| w == b"OHAI") {
            return Ok(());
        }
    }
    if captured.is_empty() {
        Err(Error::Protocol(
            "stub did not greet with OHAI: received 0 bytes after MEM_END — the \
             stub is not executing (or produced no UART output)"
                .into(),
        ))
    } else {
        let hex: String = captured
            .iter()
            .take(96)
            .map(|b| format!("{b:02x} "))
            .collect();
        Err(Error::Protocol(format!(
            "stub did not greet with OHAI: received {} raw bytes (no OHAI): {}",
            captured.len(),
            hex.trim_end()
        )))
    }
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

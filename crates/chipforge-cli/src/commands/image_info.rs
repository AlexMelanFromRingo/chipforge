use crate::image::parse_header;
use std::path::Path;

/// `chipforge image-info <file>`
pub fn run(file: &Path, json: bool) -> anyhow::Result<()> {
    let bytes = std::fs::read(file)?;
    let h = parse_header(&bytes)?;
    if json {
        println!(
            "{{\"magic_ok\":{},\"segments\":{},\"flash_mode\":{:?},\"flash_size\":{:?},\"flash_freq\":{:?},\"entry\":\"0x{:08X}\",\"file_len\":{}}}",
            h.magic_ok,
            h.segments,
            h.flash_mode,
            h.flash_size,
            h.flash_freq,
            h.entry,
            bytes.len()
        );
    } else {
        println!(
            "Magic:      {}",
            if h.magic_ok { "OK (0xE9)" } else { "BAD" }
        );
        println!("Segments:   {}", h.segments);
        println!("Flash mode: {}", h.flash_mode);
        println!("Flash size: {}", h.flash_size);
        println!("Flash freq: {}", h.flash_freq);
        println!("Entry:      0x{:08X}", h.entry);
        println!("File size:  {} bytes", bytes.len());
    }
    Ok(())
}

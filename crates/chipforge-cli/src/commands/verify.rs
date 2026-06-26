use crate::cli::Cli;
use crate::commands::open_programmer;
use md5::{Digest, Md5};
use std::path::Path;

/// `chipforge verify --addr A FILE`
pub fn run(cli: &Cli, addr: u32, file: &Path) -> anyhow::Result<()> {
    let data = std::fs::read(file)?;
    let mut prog = open_programmer(cli)?;
    prog.connect()?;
    let dev = prog.flash_md5(addr, data.len() as u32)?;
    let local: [u8; 16] = Md5::digest(&data).into();
    if dev == local {
        println!(
            "VERIFIED: flash at 0x{addr:08X} matches {} ({} bytes).",
            file.display(),
            data.len()
        );
        Ok(())
    } else {
        anyhow::bail!(
            "MISMATCH: flash at 0x{addr:08X} does NOT match {}",
            file.display()
        );
    }
}

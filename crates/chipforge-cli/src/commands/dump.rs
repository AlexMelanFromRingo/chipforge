use crate::cli::Cli;
use crate::commands::{CliProgress, open_programmer};
use std::path::Path;

/// `chipforge dump --addr A --size N -o FILE`
pub fn run(cli: &Cli, addr: u32, size: u32, out: &Path) -> anyhow::Result<()> {
    let mut prog = open_programmer(cli)?;
    prog.connect()?;
    let mut progress = CliProgress::new();
    let data = prog.read_flash(addr, size, &mut progress)?;
    std::fs::write(out, &data)?;
    println!(
        "Wrote {} bytes from 0x{addr:08X} to {}",
        data.len(),
        out.display()
    );
    Ok(())
}

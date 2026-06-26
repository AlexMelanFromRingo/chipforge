use crate::cli::Cli;
use crate::commands::{CliProgress, open_programmer, run_gate};
use chipforge_core::WriteOpts;
use std::path::Path;

/// `chipforge flash --addr A FILE [--no-compress] [--reboot]`
pub fn run(
    cli: &Cli,
    addr: u32,
    file: &Path,
    no_compress: bool,
    reboot: bool,
) -> anyhow::Result<()> {
    let data = std::fs::read(file)?;
    let mut prog = open_programmer(cli)?;
    prog.connect()?;
    let info = prog.chip_info()?;
    run_gate(&mut *prog, &info, cli.i_have_backup)?;
    let opts = WriteOpts {
        compress: !no_compress,
        reboot,
    };
    let mut sink = CliProgress::new();
    eprintln!(
        "Writing {} bytes to 0x{addr:08X} ({}) ...",
        data.len(),
        if opts.compress { "compressed" } else { "raw" }
    );
    prog.write_flash(addr, &data, &opts, &mut sink)?;
    println!(
        "Flash OK ({} bytes at 0x{addr:08X}, MD5 verified).",
        data.len()
    );
    if reboot {
        println!("Rebooted into application.");
    }
    Ok(())
}

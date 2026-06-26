use crate::cli::Cli;
use crate::commands::{open_programmer, run_gate};
use anyhow::{anyhow, bail};

/// `chipforge erase [--region ADDR:LEN]`
pub fn run(cli: &Cli, region: Option<&str>) -> anyhow::Result<()> {
    let mut prog = open_programmer(cli)?;
    prog.connect()?;
    let info = prog.chip_info()?;
    run_gate(&mut *prog, &info, cli.i_have_backup)?;
    match region {
        None => {
            eprintln!("Erasing entire flash ...");
            prog.erase_flash()?;
            println!("Erased entire flash.");
        }
        Some(r) => {
            let (off, len) = parse_region(r)?;
            eprintln!("Erasing region 0x{off:X}..0x{:X} ...", off + len);
            prog.erase_region(off, len)?;
            println!("Erased region 0x{off:X} ({len} bytes).");
        }
    }
    Ok(())
}

fn parse_region(s: &str) -> anyhow::Result<(u32, u32)> {
    let (a, b) = s
        .split_once(':')
        .ok_or_else(|| anyhow!("region must be ADDR:LEN"))?;
    let off = crate::cli::parse_u32(a.trim()).map_err(|e| anyhow!(e))?;
    let len = crate::cli::parse_u32(b.trim()).map_err(|e| anyhow!(e))?;
    if off % 0x1000 != 0 || len % 0x1000 != 0 {
        bail!("region must be 4KB-aligned");
    }
    Ok((off, len))
}

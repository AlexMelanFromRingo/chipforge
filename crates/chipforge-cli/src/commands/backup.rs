use crate::cli::Cli;
use crate::commands::{CliProgress, backup_input, backups_dir, now_unix, open_programmer};
use chipforge_core::perform_backup;
use std::path::Path;

/// `chipforge backup [-o FILE]` — full flash dump with a verified sidecar.
pub fn run(cli: &Cli, out: Option<&Path>) -> anyhow::Result<()> {
    let mut prog = open_programmer(cli)?;
    prog.connect()?;
    let info = prog.chip_info()?;
    let input = backup_input(&info)?;
    let ts = now_unix();
    let path = match out {
        Some(p) => p.to_path_buf(),
        None => {
            let dir = backups_dir()?;
            std::fs::create_dir_all(&dir)?;
            let mac = input
                .mac
                .clone()
                .unwrap_or_else(|| "unknown".into())
                .replace(':', "");
            dir.join(format!("{ts}-{mac}.bin"))
        }
    };
    let mut sink = CliProgress::new();
    eprintln!(
        "Backing up {} ({} bytes) ...",
        input.chip, input.flash_bytes
    );
    perform_backup(&mut *prog, &input, &path, ts, &mut sink)?;
    println!(
        "Backup OK ({} bytes, MD5 verified) -> {}",
        input.flash_bytes,
        path.display()
    );
    println!("Metadata -> {}.json", path.display());
    Ok(())
}

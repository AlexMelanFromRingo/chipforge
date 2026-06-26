use crate::cli::Cli;
use crate::commands::{CliProgress, open_programmer};
use anyhow::{Context, anyhow, bail};
use chipforge_core::{BackupMetadata, write_sidecar};
use md5::{Digest, Md5};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// `chipforge backup [-o FILE]` — full flash dump with a verified sidecar.
pub fn run(cli: &Cli, out: Option<&Path>) -> anyhow::Result<()> {
    let mut prog = open_programmer(cli)?;
    prog.connect()?;
    let info = prog.chip_info()?;
    let size = info
        .flash_size
        .ok_or_else(|| {
            anyhow!("flash size unknown; backup needs --stub (build with --features stub-gpl)")
        })?
        .bytes();

    let mac = info.mac.map(|m| m.to_string());
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = resolve_out(out, mac.as_deref(), now)?;

    eprintln!(
        "Backing up {} ({size} bytes) from {} ...",
        info.kind,
        info.flash_size.unwrap()
    );
    let mut progress = CliProgress::new();
    let data = prog.read_flash(0, size, &mut progress)?; // device MD5 verified inside

    // Second, independent verification: device SPI_FLASH_MD5 vs local MD5.
    let local = Md5::digest(&data);
    let dev = prog.flash_md5(0, size)?;
    if local.as_slice() != dev {
        bail!("verification failed: device SPI_FLASH_MD5 != MD5 of read data");
    }
    let md5_hex = hex16(&local);

    std::fs::write(&path, &data).with_context(|| format!("writing {}", path.display()))?;
    let meta = BackupMetadata {
        tool: "chipforge".into(),
        tool_version: env!("CARGO_PKG_VERSION").into(),
        chip: info.kind.to_string(),
        mac,
        flash_size: info.flash_size.map(|s| s.to_string()),
        flash_jedec: info.flash_jedec.map(|j| format!("0x{j:06X}")),
        backend: "native".into(),
        converter: None,
        addr: 0,
        len: size,
        md5: md5_hex,
        created_unix: now,
    };
    write_sidecar(&path, &meta)?;
    println!(
        "Backup OK ({size} bytes, MD5 verified) -> {}",
        path.display()
    );
    println!("Metadata -> {}.json", path.display());
    Ok(())
}

fn hex16(d: &[u8]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

fn resolve_out(out: Option<&Path>, mac: Option<&str>, ts: u64) -> anyhow::Result<PathBuf> {
    if let Some(p) = out {
        return Ok(p.to_path_buf());
    }
    let dir = dirs::home_dir()
        .ok_or_else(|| anyhow!("cannot determine home dir; pass -o"))?
        .join(".chipforge")
        .join("backups");
    std::fs::create_dir_all(&dir)?;
    let mac = mac.unwrap_or("unknown").replace(':', "");
    Ok(dir.join(format!("{ts}-{mac}.bin")))
}

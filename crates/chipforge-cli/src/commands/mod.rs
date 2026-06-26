pub mod backup;
pub mod diff;
pub mod dump;
pub mod erase;
pub mod flash;
pub mod image_info;
pub mod info;
pub mod ports;
pub mod verify;

use crate::cli::{Backend, Cli};
use anyhow::{Context, anyhow};
use chipforge_core::{
    BackupInput, ChipInfo, ClassicReset, GateOutcome, Programmer, ProgressSink, SerialTransport,
    ensure_backup_gate,
};
use chipforge_esp::{NativeBackend, sim::Esp8266Sim};
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

/// Build a connected-capable Programmer from CLI options (does not connect yet).
pub fn open_programmer(cli: &Cli) -> anyhow::Result<Box<dyn Programmer>> {
    if cli.backend == Backend::Espflash {
        if cli.sim {
            return Err(anyhow!(
                "--sim is the ESP8266 native simulator; not valid with --backend espflash"
            ));
        }
        #[cfg(feature = "backend-espflash")]
        {
            let port = resolve_port(cli)?;
            return Ok(Box::new(chipforge_espflash::EspflashBackend::new(
                port, cli.baud, true,
            )));
        }
        #[cfg(not(feature = "backend-espflash"))]
        {
            return Err(anyhow!(
                "the espflash backend is not in this build; rebuild with --features backend-espflash"
            ));
        }
    }
    if cli.sim {
        return Ok(Box::new(
            NativeBackend::new(Esp8266Sim::new(), ClassicReset::default()).use_stub(cli.stub),
        ));
    }
    let port = resolve_port(cli)?;
    let t = SerialTransport::open(&port, cli.baud)
        .with_context(|| format!("opening serial port {port}"))?;
    Ok(Box::new(
        NativeBackend::new(t, ClassicReset::default()).use_stub(cli.stub),
    ))
}

/// Pick the serial port: explicit `--port`, else the first detected converter.
fn resolve_port(cli: &Cli) -> anyhow::Result<String> {
    if let Some(p) = &cli.port {
        return Ok(p.clone());
    }
    let ports = chipforge_core::list_ports()?;
    if let Some(p) = ports.iter().find(|p| p.converter.is_some()) {
        return Ok(p.port_name.clone());
    }
    Err(anyhow!(
        "no USB-UART converter found; specify --port (e.g. -p COM6 or -p /dev/ttyUSB0)"
    ))
}

/// A simple stderr progress reporter (no extra dependencies).
pub struct CliProgress {
    total: u64,
    done: u64,
}

impl CliProgress {
    pub fn new() -> Self {
        Self { total: 0, done: 0 }
    }
}

impl Default for CliProgress {
    fn default() -> Self {
        Self::new()
    }
}

impl ProgressSink for CliProgress {
    fn start(&mut self, total: u64) {
        self.total = total;
        self.done = 0;
    }
    fn advance(&mut self, by: u64) {
        self.done += by;
        let pct = self.done * 100 / self.total.max(1);
        eprint!("\r  {}/{} bytes ({pct}%)   ", self.done, self.total);
        let _ = std::io::stderr().flush();
    }
    fn finish(&mut self) {
        eprintln!();
    }
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn backup_input(info: &ChipInfo) -> anyhow::Result<BackupInput> {
    let fs = info
        .flash_size
        .ok_or_else(|| anyhow::anyhow!("flash size unknown; write/erase needs --stub"))?;
    Ok(BackupInput {
        chip: info.kind.to_string(),
        mac: info.mac.map(|m| m.to_string()),
        flash_size: fs.to_string(),
        flash_jedec: info.flash_jedec,
        backend: "native".into(),
        flash_bytes: fs.bytes(),
    })
}

pub fn backups_dir() -> anyhow::Result<std::path::PathBuf> {
    Ok(dirs::home_dir()
        .ok_or_else(|| anyhow::anyhow!("cannot determine home dir"))?
        .join(".chipforge")
        .join("backups"))
}

/// Run the backup gate before a destructive op; print and return the outcome.
pub fn run_gate(
    prog: &mut dyn Programmer,
    info: &ChipInfo,
    i_have_backup: bool,
) -> anyhow::Result<()> {
    let input = backup_input(info)?;
    let dir = backups_dir()?;
    let mut sink = CliProgress::new();
    if i_have_backup {
        eprintln!(
            "WARNING: --i-have-backup set; SKIPPING the automatic backup gate. \
             You are responsible for having a recoverable backup."
        );
    }
    match ensure_backup_gate(prog, &input, &dir, now_unix(), i_have_backup, &mut sink)? {
        GateOutcome::AlreadyBackedUp(p) => {
            eprintln!(
                "Backup gate OK: verified backup already exists at {}",
                p.display()
            )
        }
        GateOutcome::AutoBackedUp(p) => {
            eprintln!(
                "Backup gate: made a fresh verified backup at {}",
                p.display()
            )
        }
        GateOutcome::Overridden => {}
    }
    Ok(())
}

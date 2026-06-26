pub mod backup;
pub mod diff;
pub mod dump;
pub mod image_info;
pub mod info;
pub mod ports;

use crate::cli::{Backend, Cli};
use anyhow::{Context, anyhow};
use chipforge_core::{ClassicReset, Programmer, ProgressSink, SerialTransport};
use chipforge_esp::{NativeBackend, sim::Esp8266Sim};
use std::io::Write;

/// Build a connected-capable Programmer from CLI options (does not connect yet).
pub fn open_programmer(cli: &Cli) -> anyhow::Result<Box<dyn Programmer>> {
    if cli.backend != Backend::Native {
        return Err(anyhow!(
            "only the native backend is available in this build (1.0)"
        ));
    }
    if cli.sim {
        return Ok(Box::new(
            NativeBackend::new(Esp8266Sim::new(), ClassicReset::default()).use_stub(cli.stub),
        ));
    }
    let port = resolve_port(cli)?;
    let t = SerialTransport::open(&port, cli.baud)
        .with_context(|| format!("opening serial port {port}"))?;
    Ok(Box::new(NativeBackend::new(t, ClassicReset::default()).use_stub(cli.stub)))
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
        let pct = if self.total > 0 { self.done * 100 / self.total } else { 0 };
        eprint!("\r  {}/{} bytes ({pct}%)   ", self.done, self.total);
        let _ = std::io::stderr().flush();
    }
    fn finish(&mut self) {
        eprintln!();
    }
}

pub mod diff;
pub mod image_info;
pub mod info;
pub mod ports;

use crate::cli::{Backend, Cli};
use anyhow::{Context, anyhow};
use chipforge_core::{ClassicReset, Programmer, SerialTransport};
use chipforge_esp::{NativeBackend, sim::Esp8266Sim};

/// Build a connected-capable Programmer from CLI options (does not connect yet).
pub fn open_programmer(cli: &Cli) -> anyhow::Result<Box<dyn Programmer>> {
    if cli.backend != Backend::Native {
        return Err(anyhow!(
            "only the native backend is available in this build (1.0)"
        ));
    }
    if cli.sim {
        return Ok(Box::new(NativeBackend::new(
            Esp8266Sim::new(),
            ClassicReset::default(),
        )));
    }
    let port = resolve_port(cli)?;
    let t = SerialTransport::open(&port, cli.baud)
        .with_context(|| format!("opening serial port {port}"))?;
    Ok(Box::new(NativeBackend::new(t, ClassicReset::default())))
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

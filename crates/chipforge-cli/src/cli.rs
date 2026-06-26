use clap::{Parser, Subcommand, ValueEnum};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Backend {
    Native,
    Espflash,
}

/// chipforge — modular flasher/dumper for microcontroller boards.
#[derive(Debug, Parser)]
#[command(name = "chipforge", version, about)]
pub struct Cli {
    /// Serial port (e.g. COM6 or /dev/ttyUSB0). Auto-detected if omitted.
    #[arg(short, long, global = true, env = "CHIPFORGE_PORT")]
    pub port: Option<String>,

    /// Baud rate for the initial connection.
    #[arg(
        short,
        long,
        global = true,
        default_value_t = 115_200,
        env = "CHIPFORGE_BAUD"
    )]
    pub baud: u32,

    /// Protocol backend.
    #[arg(long, global = true, value_enum, default_value_t = Backend::Native, env = "CHIPFORGE_BACKEND")]
    pub backend: Backend,

    /// Use the in-process ESP8266 simulator instead of real hardware.
    #[arg(long, global = true, hide = true, env = "CHIPFORGE_SIM")]
    pub sim: bool,

    /// Emit machine-readable JSON where supported.
    #[arg(long, global = true)]
    pub json: bool,

    /// Increase log verbosity.
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    pub verbose: u8,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// List serial ports and detected USB-UART converters.
    Ports,
    /// Identify the connected chip (kind, MAC, flash id/size).
    Info,
    /// Parse an ESP firmware image header (offline).
    ImageInfo {
        /// Path to a .bin image.
        file: std::path::PathBuf,
    },
    /// Compare two binary dumps (offline).
    Diff {
        a: std::path::PathBuf,
        b: std::path::PathBuf,
    },
}

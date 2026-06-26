use clap::{Parser, Subcommand, ValueEnum};

/// Parse a u32 in decimal or `0x`-hex.
pub fn parse_u32(s: &str) -> Result<u32, String> {
    let t = s.trim();
    let r = if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        u32::from_str_radix(h, 16)
    } else {
        t.parse::<u32>()
    };
    r.map_err(|e| format!("invalid number '{s}': {e}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Backend {
    Native,
    Espflash,
}

/// chipforge — modular flasher/dumper for microcontroller boards.
#[derive(Debug, Clone, Parser)]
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

    /// Upload the flasher stub (needed to read flash; build with --features stub-gpl).
    #[arg(long, global = true)]
    pub stub: bool,

    /// Skip the automatic backup gate before write/erase (you assert a backup exists elsewhere).
    #[arg(long, global = true)]
    pub i_have_backup: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Clone, Subcommand)]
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
    /// Read a flash region to a file (requires --stub).
    Dump {
        #[arg(long, value_parser = parse_u32)]
        addr: u32,
        #[arg(long, value_parser = parse_u32)]
        size: u32,
        #[arg(short, long)]
        out: std::path::PathBuf,
    },
    /// Back up the entire flash to a file with a verified MD5 sidecar (requires --stub).
    Backup {
        #[arg(short, long)]
        out: Option<std::path::PathBuf>,
    },
    /// Erase flash (whole chip, or a 4KB-aligned region "ADDR:LEN"). Requires --stub.
    Erase {
        /// Region to erase as ADDR:LEN (hex ok), e.g. 0x0:0x1000. Omit for whole chip.
        #[arg(long)]
        region: Option<String>,
    },
    /// Write a binary to flash at ADDR (requires --stub; runs the backup gate first).
    Flash {
        #[arg(long, value_parser = parse_u32)]
        addr: u32,
        file: std::path::PathBuf,
        /// Write uncompressed (default compresses with deflate).
        #[arg(long)]
        no_compress: bool,
        /// Reboot the chip into the app after a verified write.
        #[arg(long)]
        reboot: bool,
    },
    /// Verify a flash region against a file by MD5 (requires --stub).
    Verify {
        #[arg(long, value_parser = parse_u32)]
        addr: u32,
        file: std::path::PathBuf,
    },
    /// Launch the interactive terminal UI.
    Tui,
}

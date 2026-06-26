mod cli;
mod commands;
mod image;
mod tui;

use clap::Parser;
use cli::{Cli, Command};

fn main() -> anyhow::Result<()> {
    let args = Cli::parse();
    let level = match args.verbose {
        0 => "warn",
        1 => "info",
        _ => "debug",
    };
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new(level))
        .with_writer(std::io::stderr)
        .init();

    match &args.command {
        Command::Ports => commands::ports::run(args.json),
        Command::Info => commands::info::run(&args),
        Command::ImageInfo { file } => commands::image_info::run(file, args.json),
        Command::Diff { a, b } => commands::diff::run(a, b, args.json),
        Command::Dump { addr, size, out } => commands::dump::run(&args, *addr, *size, out),
        Command::Backup { out } => commands::backup::run(&args, out.as_deref()),
        Command::Erase { region } => commands::erase::run(&args, region.as_deref()),
        Command::Flash {
            addr,
            file,
            no_compress,
            reboot,
        } => commands::flash::run(&args, *addr, file, *no_compress, *reboot),
        Command::Verify { addr, file } => commands::verify::run(&args, *addr, file),
        Command::Tui => tui::run(&args),
    }
}

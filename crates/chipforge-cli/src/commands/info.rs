use crate::cli::Cli;
use crate::commands::open_programmer;

/// `chipforge info`
pub fn run(cli: &Cli) -> anyhow::Result<()> {
    let mut prog = open_programmer(cli)?;
    prog.connect()?;
    let info = prog.chip_info()?;
    let mac = info.mac.map(|m| m.to_string());
    let flash_size = info.flash_size.map(|s| s.to_string());
    let jedec = info.flash_jedec.map(|j| format!("0x{j:06X}"));

    if cli.json {
        println!(
            "{{\"chip\":{:?},\"mac\":{},\"flash_size\":{},\"flash_jedec\":{},\"features\":{:?}}}",
            info.kind.to_string(),
            json_opt(&mac),
            json_opt(&flash_size),
            json_opt(&jedec),
            info.features,
        );
    } else {
        let flash_hint = "(unknown — run with --stub to read flash id)";
        println!("Chip:        {}", info.kind);
        println!("MAC:         {}", mac.as_deref().unwrap_or("(unknown)"));
        println!(
            "Flash size:  {}",
            flash_size.as_deref().unwrap_or(flash_hint)
        );
        println!(
            "Flash JEDEC: {}",
            match &jedec {
                Some(j) if j != "0x000000" => j.as_str(),
                _ => flash_hint,
            }
        );
        println!("Features:    {}", info.features.join(", "));
    }
    Ok(())
}

fn json_opt(v: &Option<String>) -> String {
    match v {
        Some(s) => format!("{s:?}"),
        None => "null".into(),
    }
}

use chipforge_core::list_ports;

/// `chipforge ports`
pub fn run(json: bool) -> anyhow::Result<()> {
    let ports = list_ports()?;
    if json {
        // Minimal hand-rolled JSON to avoid serializing serialport types.
        let items: Vec<String> = ports
            .iter()
            .map(|p| {
                format!(
                    "{{\"port\":{:?},\"vid\":{},\"pid\":{},\"converter\":{:?}}}",
                    p.port_name,
                    p.vid.map(|v| v as i64).unwrap_or(-1),
                    p.pid.map(|v| v as i64).unwrap_or(-1),
                    p.converter.map(|c| c.name).unwrap_or("")
                )
            })
            .collect();
        println!("[{}]", items.join(","));
        return Ok(());
    }
    if ports.is_empty() {
        println!("No USB serial ports found.");
        return Ok(());
    }
    for p in ports {
        let conv = p.converter.map(|c| c.name).unwrap_or("unknown converter");
        let ids = match (p.vid, p.pid) {
            (Some(v), Some(d)) => format!("{v:04x}:{d:04x}"),
            _ => "----:----".into(),
        };
        println!("{:<20} {ids}  {conv}", p.port_name);
    }
    Ok(())
}

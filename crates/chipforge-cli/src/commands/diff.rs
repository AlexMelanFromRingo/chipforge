use std::path::Path;

/// `chipforge diff <a> <b>` — byte compare two dumps.
pub fn run(a: &Path, b: &Path, json: bool) -> anyhow::Result<()> {
    let da = std::fs::read(a)?;
    let db = std::fs::read(b)?;
    let min = da.len().min(db.len());
    let first_diff = (0..min).find(|&i| da[i] != db[i]);
    let diff_count = (0..min).filter(|&i| da[i] != db[i]).count() + da.len().abs_diff(db.len());
    let identical = da == db;

    if json {
        println!(
            "{{\"identical\":{},\"len_a\":{},\"len_b\":{},\"first_diff\":{},\"diff_bytes\":{}}}",
            identical,
            da.len(),
            db.len(),
            first_diff.map(|o| o as i64).unwrap_or(-1),
            diff_count,
        );
    } else if identical {
        println!("Identical ({} bytes).", da.len());
    } else {
        println!("Differ.");
        println!("  size A: {} bytes", da.len());
        println!("  size B: {} bytes", db.len());
        match first_diff {
            Some(o) => println!("  first difference at offset 0x{o:X}"),
            None => println!("  common prefix identical; lengths differ"),
        }
        println!("  differing bytes: {diff_count}");
    }
    Ok(())
}

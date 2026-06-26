use crate::{Programmer, ProgressSink, Result};
use md5::Digest;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Sidecar metadata written next to a backup `.bin` (as `<name>.bin.json`).
#[derive(Debug, Clone, Serialize)]
pub struct BackupMetadata {
    pub tool: String,
    pub tool_version: String,
    pub chip: String,
    pub mac: Option<String>,
    pub flash_size: Option<String>,
    pub flash_jedec: Option<String>,
    pub backend: String,
    pub converter: Option<String>,
    pub addr: u32,
    pub len: u32,
    pub md5: String,
    pub created_unix: u64,
}

/// Write `<bin_path>.json` containing the metadata.
pub fn write_sidecar(bin_path: &Path, meta: &BackupMetadata) -> Result<()> {
    let json = serde_json::to_string_pretty(meta)
        .map_err(|e| crate::Error::Protocol(format!("serialize metadata: {e}")))?;
    let side = sidecar_path(bin_path);
    std::fs::write(side, json)?;
    Ok(())
}

/// Compute the sidecar path for a backup file.
pub fn sidecar_path(bin_path: &Path) -> std::path::PathBuf {
    let mut s = bin_path.as_os_str().to_os_string();
    s.push(".json");
    std::path::PathBuf::from(s)
}

/// Metadata inputs for a backup (gathered from `ChipInfo` by the caller).
#[derive(Debug, Clone)]
pub struct BackupInput {
    pub chip: String,
    pub mac: Option<String>,
    pub flash_size: String,
    pub flash_jedec: Option<u32>,
    pub backend: String,
    pub flash_bytes: u32,
}

/// Lowercase hex of a 16-byte digest.
pub fn md5_hex(d: &[u8; 16]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

/// Full flash read + dual MD5 verify + write `.bin` and `.json` sidecar.
/// Returns the verified MD5. Never writes a file unless both checks pass.
pub fn perform_backup(
    prog: &mut dyn Programmer,
    input: &BackupInput,
    out: &Path,
    created_unix: u64,
    sink: &mut dyn ProgressSink,
) -> Result<[u8; 16]> {
    let data = prog.read_flash(0, input.flash_bytes, sink)?;
    let local: [u8; 16] = md5::Md5::digest(&data).into();
    let dev = prog.flash_md5(0, input.flash_bytes)?;
    if local != dev {
        return Err(crate::Error::Verify(
            "backup verify: device MD5 != local MD5".into(),
        ));
    }
    std::fs::write(out, &data)?;
    let meta = BackupMetadata {
        tool: "chipforge".into(),
        tool_version: env!("CARGO_PKG_VERSION").into(),
        chip: input.chip.clone(),
        mac: input.mac.clone(),
        flash_size: Some(input.flash_size.clone()),
        flash_jedec: input.flash_jedec.map(|j| format!("0x{j:06X}")),
        backend: input.backend.clone(),
        converter: None,
        addr: 0,
        len: input.flash_bytes,
        md5: md5_hex(&local),
        created_unix,
    };
    write_sidecar(out, &meta)?;
    Ok(local)
}

/// Find a backup sidecar in `dir` whose `md5` and `len` match. Returns the .bin path.
pub fn find_matching_backup(dir: &Path, md5_hex: &str, len: u32) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for e in entries.flatten() {
        let p = e.path();
        if p.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&p) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let m = v.get("md5").and_then(|x| x.as_str());
        let l = v.get("len").and_then(|x| x.as_u64());
        if m == Some(md5_hex) && l == Some(len as u64) {
            let s = p.to_string_lossy();
            let bin = PathBuf::from(s.trim_end_matches(".json").to_string());
            // Only count it as a real backup if the .bin actually exists on disk
            // (a stale sidecar whose .bin was deleted must NOT satisfy the gate).
            if bin.exists() {
                return Some(bin);
            }
        }
    }
    None
}

/// Outcome of the backup gate.
#[derive(Debug)]
pub enum GateOutcome {
    AlreadyBackedUp(PathBuf),
    AutoBackedUp(PathBuf),
    Overridden,
}

/// Ensure a verified backup of the CURRENT flash exists before a destructive op.
pub fn ensure_backup_gate(
    prog: &mut dyn Programmer,
    input: &BackupInput,
    backups_dir: &Path,
    created_unix: u64,
    override_gate: bool,
    sink: &mut dyn ProgressSink,
) -> Result<GateOutcome> {
    if override_gate {
        return Ok(GateOutcome::Overridden);
    }
    let cur = prog.flash_md5(0, input.flash_bytes)?;
    let cur_hex = md5_hex(&cur);
    if let Some(p) = find_matching_backup(backups_dir, &cur_hex, input.flash_bytes) {
        return Ok(GateOutcome::AlreadyBackedUp(p));
    }
    std::fs::create_dir_all(backups_dir)?;
    let mac = input
        .mac
        .clone()
        .unwrap_or_else(|| "unknown".into())
        .replace(':', "");
    let out = backups_dir.join(format!("{created_unix}-{mac}.bin"));
    perform_backup(prog, input, &out, created_unix, sink)?;
    Ok(GateOutcome::AutoBackedUp(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidecar_path_appends_json() {
        let p = sidecar_path(Path::new("/tmp/fw.bin"));
        assert_eq!(p.to_str().unwrap(), "/tmp/fw.bin.json");
    }

    #[test]
    fn metadata_serializes_with_expected_keys() {
        let m = BackupMetadata {
            tool: "chipforge".into(),
            tool_version: "0.1.0".into(),
            chip: "ESP8266".into(),
            mac: Some("5c:cf:7f:01:02:03".into()),
            flash_size: Some("4MB".into()),
            flash_jedec: Some("0xEF4016".into()),
            backend: "native".into(),
            converter: Some("WCH CH340/CH341".into()),
            addr: 0,
            len: 4096,
            md5: "d41d8cd98f00b204e9800998ecf8427e".into(),
            created_unix: 1_700_000_000,
        };
        let json = serde_json::to_string(&m).unwrap();
        assert!(json.contains("\"chip\":\"ESP8266\""));
        assert!(json.contains("\"md5\":\"d41d8cd98f00b204e9800998ecf8427e\""));
    }
}

#[cfg(test)]
mod gate_tests {
    use super::*;
    use crate::{ChipInfo, ChipKind, Programmer, ProgressSink, WriteOpts};
    use md5::{Digest, Md5};

    struct FakeProg {
        flash: Vec<u8>,
    }
    impl Programmer for FakeProg {
        fn connect(&mut self) -> crate::Result<()> {
            Ok(())
        }
        fn chip_info(&mut self) -> crate::Result<ChipInfo> {
            Ok(ChipInfo {
                kind: ChipKind::Esp8266,
                mac: None,
                flash_size: None,
                flash_jedec: None,
                features: vec![],
            })
        }
        fn read_flash(
            &mut self,
            addr: u32,
            len: u32,
            _s: &mut dyn ProgressSink,
        ) -> crate::Result<Vec<u8>> {
            let a = addr as usize;
            Ok(self.flash[a..a + len as usize].to_vec())
        }
        fn flash_md5(&mut self, addr: u32, len: u32) -> crate::Result<[u8; 16]> {
            let a = addr as usize;
            Ok(Md5::digest(&self.flash[a..a + len as usize]).into())
        }
        fn write_flash(
            &mut self,
            _a: u32,
            _d: &[u8],
            _o: &WriteOpts,
            _s: &mut dyn ProgressSink,
        ) -> crate::Result<()> {
            Ok(())
        }
        fn erase_flash(&mut self) -> crate::Result<()> {
            Ok(())
        }
        fn erase_region(&mut self, _o: u32, _s: u32) -> crate::Result<()> {
            Ok(())
        }
        fn reset_run(&mut self) -> crate::Result<()> {
            Ok(())
        }
    }

    fn input(bytes: u32) -> BackupInput {
        BackupInput {
            chip: "ESP8266".into(),
            mac: Some("aa:bb:cc:dd:ee:ff".into()),
            flash_size: "256KB".into(),
            flash_jedec: Some(0x0016_40EF),
            backend: "native".into(),
            flash_bytes: bytes,
        }
    }

    fn tmpdir() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("cf-gate-{}-{}", std::process::id(), line!()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn gate_auto_backs_up_then_finds_it() {
        let mut prog = FakeProg {
            flash: (0..4096u32).map(|i| (i % 251) as u8).collect(),
        };
        let dir = tmpdir();
        let inp = input(4096);
        let mut sink = crate::NoopProgress;
        // First run: no backup exists -> AutoBackedUp.
        let o1 = ensure_backup_gate(&mut prog, &inp, &dir, 1000, false, &mut sink).unwrap();
        assert!(matches!(o1, GateOutcome::AutoBackedUp(_)));
        // Second run: the just-made backup matches current flash -> AlreadyBackedUp.
        let o2 = ensure_backup_gate(&mut prog, &inp, &dir, 1001, false, &mut sink).unwrap();
        assert!(matches!(o2, GateOutcome::AlreadyBackedUp(_)));
    }

    #[test]
    fn gate_override_skips() {
        let mut prog = FakeProg {
            flash: vec![0u8; 4096],
        };
        let dir = tmpdir();
        let mut sink = crate::NoopProgress;
        let o = ensure_backup_gate(&mut prog, &input(4096), &dir, 1, true, &mut sink).unwrap();
        assert!(matches!(o, GateOutcome::Overridden));
    }
}

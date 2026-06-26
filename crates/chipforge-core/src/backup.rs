use crate::Result;
use serde::Serialize;
use std::path::Path;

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

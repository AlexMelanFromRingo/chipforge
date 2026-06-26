use assert_cmd::Command;
use predicates::str::contains;

#[test]
fn info_against_simulator_json() {
    Command::cargo_bin("chipforge")
        .unwrap()
        .args(["--sim", "info", "--json"])
        .assert()
        .success()
        .stdout(contains("\"chip\":\"ESP8266\""))
        .stdout(contains("\"flash_size\":\"4MB\""))
        .stdout(contains("18:fe:34:ab:cd:ef"));
}

#[test]
fn info_against_simulator_human() {
    Command::cargo_bin("chipforge")
        .unwrap()
        .args(["--sim", "info"])
        .assert()
        .success()
        .stdout(contains("ESP8266"))
        .stdout(contains("4MB"));
}

#[test]
fn image_info_parses_crafted_header() {
    let dir = tempdir_like();
    let path = dir.join("fw.bin");
    std::fs::write(&path, [0xE9u8, 0x02, 0x02, 0x40, 0x04, 0x00, 0x10, 0x40]).unwrap();
    Command::cargo_bin("chipforge")
        .unwrap()
        .args(["image-info", path.to_str().unwrap()])
        .assert()
        .success()
        .stdout(contains("Flash size: 4MB"))
        .stdout(contains("Entry:      0x40100004"));
}

#[test]
fn diff_detects_difference() {
    let dir = tempdir_like();
    let a = dir.join("a.bin");
    let b = dir.join("b.bin");
    std::fs::write(&a, [1u8, 2, 3, 4]).unwrap();
    std::fs::write(&b, [1u8, 2, 9, 4]).unwrap();
    Command::cargo_bin("chipforge")
        .unwrap()
        .args(["diff", a.to_str().unwrap(), b.to_str().unwrap()])
        .assert()
        .success()
        .stdout(contains("first difference at offset 0x2"));
}

/// Minimal temp-dir helper (avoids an extra dev-dependency).
fn tempdir_like() -> std::path::PathBuf {
    let mut d = std::env::temp_dir();
    d.push(format!("chipforge-test-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn dump_without_stub_errors() {
    Command::cargo_bin("chipforge")
        .unwrap()
        .args(["--sim", "dump", "--addr", "0", "--size", "0x10", "-o"])
        .arg(tempdir_like().join("d.bin"))
        .assert()
        .failure()
        .stderr(contains("stub"));
}

#[cfg(feature = "stub-gpl")]
#[test]
fn dump_with_stub_writes_region() {
    let out = tempdir_like().join("region.bin");
    Command::cargo_bin("chipforge")
        .unwrap()
        .args([
            "--sim", "--stub", "dump", "--addr", "0x0", "--size", "0x2000", "-o",
        ])
        .arg(&out)
        .assert()
        .success();
    let data = std::fs::read(&out).unwrap();
    assert_eq!(data.len(), 0x2000);
    let expected: Vec<u8> = (0u32..0x2000).map(|i| (i % 251) as u8).collect();
    assert_eq!(data, expected);
}

#[cfg(feature = "stub-gpl")]
#[test]
fn backup_writes_full_image_and_sidecar() {
    let out = tempdir_like().join("backup.bin");
    Command::cargo_bin("chipforge")
        .unwrap()
        .args(["--sim", "--stub", "backup", "-o"])
        .arg(&out)
        .assert()
        .success()
        .stdout(predicates::str::contains("MD5 verified"));
    let data = std::fs::read(&out).unwrap();
    assert_eq!(data.len(), 4 * 1024 * 1024); // sim reports 4MB
    let json = std::fs::read_to_string(format!("{}.json", out.display())).unwrap();
    assert!(json.contains("\"chip\": \"ESP8266\""));
    assert!(json.contains("\"flash_size\": \"4MB\""));
}

#[cfg(feature = "stub-gpl")]
#[test]
fn erase_region_runs_gate_and_succeeds() {
    // --sim --stub: gate auto-backs-up to the default dir, then erases.
    Command::cargo_bin("chipforge")
        .unwrap()
        .args(["--sim", "--stub", "erase", "--region", "0x0:0x1000"])
        .assert()
        .success()
        .stdout(predicates::str::contains("Erased region"));
}

#[cfg(feature = "stub-gpl")]
#[test]
fn flash_then_verify_roundtrip() {
    let f = tempdir_like().join("img.bin");
    // small image; sim flash is 4MB so addr 0 is fine
    std::fs::write(
        &f,
        (0..0x1800u32).map(|i| (i % 251) as u8).collect::<Vec<u8>>(),
    )
    .unwrap();
    Command::cargo_bin("chipforge")
        .unwrap()
        .args(["--sim", "--stub", "flash", "--addr", "0x0"])
        .arg(&f)
        .assert()
        .success()
        .stdout(predicates::str::contains("MD5 verified"));
    Command::cargo_bin("chipforge")
        .unwrap()
        .args(["--sim", "--stub", "verify", "--addr", "0x0"])
        .arg(&f)
        .assert()
        .success()
        .stdout(predicates::str::contains("VERIFIED"));
}

#[cfg(feature = "stub-gpl")]
#[test]
fn flash_beyond_flash_size_is_refused() {
    // sim reports 4MB; write 0x20 bytes near the very top so it overflows
    let f = tempdir_like().join("oob.bin");
    std::fs::write(&f, vec![0u8; 0x20]).unwrap();
    Command::cargo_bin("chipforge")
        .unwrap()
        .args(["--sim", "--stub", "flash", "--addr", "0x3FFFFF0"]) // 0x3FFFFF0 + 0x20 > 0x400000
        .arg(&f)
        .assert()
        .failure()
        .stderr(predicates::str::contains("beyond flash size"));
}

#[cfg(feature = "stub-gpl")]
#[test]
fn erase_region_beyond_flash_size_is_refused() {
    Command::cargo_bin("chipforge")
        .unwrap()
        .args(["--sim", "--stub", "erase", "--region", "0x3FFF000:0x2000"]) // exceeds 4MB
        .assert()
        .failure()
        .stderr(predicates::str::contains("exceeds flash size"));
}

#[cfg(not(feature = "backend-espflash"))]
#[test]
fn espflash_backend_without_feature_errors() {
    // default build has no backend-espflash feature
    Command::cargo_bin("chipforge")
        .unwrap()
        .args(["--backend", "espflash", "-p", "/dev/nonexistent", "info"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("backend-espflash"));
}

#[test]
fn espflash_backend_rejects_sim() {
    Command::cargo_bin("chipforge")
        .unwrap()
        .args(["--backend", "espflash", "--sim", "info"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("native simulator"));
}

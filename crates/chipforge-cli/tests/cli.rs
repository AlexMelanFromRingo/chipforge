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

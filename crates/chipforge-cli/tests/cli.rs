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

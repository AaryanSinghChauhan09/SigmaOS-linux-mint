// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use sigmaos_linux_mint::ComponentRegistry;
use std::process::Command;

#[test]
fn registry_and_cli_list_work() {
    // Arrange
    let mut reg = ComponentRegistry::new();
    let bin = env!("CARGO_BIN_EXE_linux-mint-ref");

    // Act
    let list = Command::new(bin).arg("list").output().expect("list");
    let no_args = Command::new(bin).output().expect("no args");
    reg.register("mint-ref", "Mint Reference")
        .expect("register");
    reg.activate("mint-ref").expect("activate");

    // Assert
    assert!(list.status.success());
    assert_eq!(no_args.status.code(), Some(2));
    assert!(reg.get("mint-ref").is_some());
}

#[test]
fn detect_scans_fixture_root_aaa() {
    // Arrange
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("usr/bin")).unwrap();
    std::fs::write(root.join("usr/bin/sigmaos-doctor"), "").unwrap();
    let bin = env!("CARGO_BIN_EXE_linux-mint-ref");

    // Act
    let out = Command::new(bin)
        .args(["detect", "--root"])
        .arg(root)
        .output()
        .expect("detect");
    let json = Command::new(bin)
        .args(["detect", "--json", "--root"])
        .arg(root)
        .output()
        .expect("detect json");

    // Assert
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("system-doctor"));
    assert!(text.contains("detected=1/"));
    assert!(json.status.success());
    let v: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(v["detected"], 1);
}

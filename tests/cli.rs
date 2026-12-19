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

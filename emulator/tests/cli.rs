// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

use std::process::Command;

#[test]
fn steps_value_is_not_treated_as_a_file() {
    let path = std::env::temp_dir().join("cris_emu_cli_halt.bin");
    std::fs::write(&path, [0x00, 0x00, 0x00, 0x00]).unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_cris_emu"))
        .arg(&path)
        .args(["--steps", "100"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "cris_emu exited with {}:\nstderr: {stderr}",
        out.status
    );
    assert!(
        !stderr.contains("cannot read 100"),
        "`--steps` value was treated as a file:\nstderr: {stderr}"
    );
    let _ = std::fs::remove_file(path);
}

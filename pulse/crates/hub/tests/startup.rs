//! The binary refuses to start in any way that would leave the bus open by accident.

use std::process::{Command, Output};

fn pulse(args: &[&str]) -> Output {
    let dir = std::env::temp_dir().join(format!("pulse-startup-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    Command::new(env!("CARGO_BIN_EXE_pulse")).args(args).current_dir(dir).output().unwrap()
}

#[test]
fn no_config_and_no_flag_is_refused() {
    let out = pulse(&[]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--dev-open"));
}

#[test]
fn open_mode_is_refused_on_a_public_address() {
    let out = pulse(&["--dev-open", "--bind", "0.0.0.0:0"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("loopback"));
}

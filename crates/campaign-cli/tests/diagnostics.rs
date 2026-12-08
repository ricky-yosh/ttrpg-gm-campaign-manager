//! The development-only binary must never accept real campaign paths.
#![cfg(feature = "development-diagnostics")]

use serde_json::Value;
use std::process::Command;

#[test]
fn diagnostics_run_on_disposable_deterministic_fixture() {
    let temporary = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_campaign-debug"))
        .arg("self-test")
        .env("TMPDIR", temporary.path())
        .env("TEMP", temporary.path())
        .env("TMP", temporary.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["status"], "passed");
    assert_eq!(report["checks"].as_array().unwrap().len(), 6);
    assert_eq!(std::fs::read_dir(temporary.path()).unwrap().count(), 0);
}

#[test]
fn diagnostics_refuse_path_arguments_and_are_not_public_rpc_methods() {
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path().join("untouched.campaign");
    std::fs::write(&path, "synthetic sentinel").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_campaign-debug"))
        .arg("self-test")
        .arg(&path)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(std::fs::read_to_string(path).unwrap(), "synthetic sentinel");
    let methods = campaign_core::campaign::Session::discover();
    assert!(!methods["methods"]
        .as_object()
        .unwrap()
        .keys()
        .any(|key| key.starts_with("debug.") || key.starts_with("diagnostic.")));
}

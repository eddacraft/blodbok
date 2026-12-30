//! NEXT-005@1. Exercise the operator and native reader as separate processes.
use std::process::Command;

fn run(case: &str) {
    let python = if cfg!(windows) { "python" } else { "python3" };
    let result = Command::new(python)
        .args([
            "-I",
            "tests/offline_reader/cases.py",
            case,
            env!("CARGO_BIN_EXE_blodbok"),
        ])
        .output()
        .expect("start the independent offline checks");
    print!("{}", String::from_utf8(result.stdout).unwrap());
    assert!(
        result.status.success(),
        "NEXT-005@1 {case} failed\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn offline_public() {
    run("public");
}

#[test]
fn offline_approval() {
    run("approval");
}

#[test]
fn offline_gated() {
    run("gated");
}

#[test]
fn offline_assets() {
    run("assets");
}

#[test]
fn offline_remote() {
    run("remote");
}

#[test]
fn offline_integrity() {
    run("integrity");
}

#[test]
fn offline_current() {
    run("current");
}

#[test]
fn offline_inactive() {
    run("inactive");
}

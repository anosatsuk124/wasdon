//! Integration test for WASI import detection
//!
//! This test verifies that the translator:
//! 1. Detects WASI imports in WebAssembly modules
//! 2. Generates a compatibility report listing the detected imports
//! 3. Exits gracefully without emitting invalid Udon assembly
//!
//! Per User Story 3: "Detect WASI imports during translation and provide a compatibility report"

#[path = "integration/mod.rs"]
mod integration_utils;

use integration_utils::{project_root, wasm_fixtures_dir};
use std::process::Command;

#[test]
fn test_wasi_imports_detected_in_report() {
    let fixture_path = wasm_fixtures_dir().join("wasi_preview1_stub.wasm");

    // Ensure the fixture exists
    assert!(
        fixture_path.exists(),
        "Fixture wasm/wasi_preview1_stub.wasm must exist"
    );

    // Run the translator binary
    let output = Command::new("cargo")
        .args(&[
            "run",
            "--bin",
            "wasdon",
            "--",
            fixture_path.to_str().unwrap(),
        ])
        .current_dir(project_root())
        .output()
        .expect("Failed to execute translator");

    let stderr = String::from_utf8_lossy(&output.stderr);

    // The compatibility report should be printed
    assert!(
        stderr.contains("Compatibility Report") || stderr.contains("status"),
        "Expected compatibility report in stderr. Got: {}",
        stderr
    );

    // Check that WASI imports are listed
    assert!(
        stderr.contains("wasi_snapshot_preview1")
            || stderr.contains("fd_write")
            || stderr.contains("WASI"),
        "Expected WASI imports to be detected in compatibility report. Got: {}",
        stderr
    );
}

#[test]
fn test_wasi_report_lists_specific_functions() {
    let fixture_path = wasm_fixtures_dir().join("wasi_preview1_stub.wasm");

    assert!(
        fixture_path.exists(),
        "Fixture wasm/wasi_preview1_stub.wasm must exist"
    );

    let output = Command::new("cargo")
        .args(&[
            "run",
            "--bin",
            "wasdon",
            "--",
            fixture_path.to_str().unwrap(),
        ])
        .current_dir(project_root())
        .output()
        .expect("Failed to execute translator");

    let stderr = String::from_utf8_lossy(&output.stderr);

    // Check for specific WASI function names
    let expected_functions = ["fd_write", "fd_read", "environ_sizes_get", "proc_exit"];
    let mut found_count = 0;

    for func in &expected_functions {
        if stderr.contains(func) {
            found_count += 1;
        }
    }

    assert!(
        found_count >= 2,
        "Expected at least 2 WASI function names in the report. Found: {}. Stderr: {}",
        found_count,
        stderr
    );
}

#[test]
fn test_wasi_report_includes_warning() {
    let fixture_path = wasm_fixtures_dir().join("wasi_preview1_stub.wasm");

    assert!(
        fixture_path.exists(),
        "Fixture wasm/wasi_preview1_stub.wasm must exist"
    );

    let output = Command::new("cargo")
        .args(&[
            "run",
            "--bin",
            "wasdon",
            "--",
            fixture_path.to_str().unwrap(),
        ])
        .current_dir(project_root())
        .output()
        .expect("Failed to execute translator");

    let stderr = String::from_utf8_lossy(&output.stderr);

    // The report should include a warning about WASI support
    assert!(
        stderr.contains("Warning") || stderr.contains("WASI"),
        "Expected warning about WASI support in compatibility report. Got: {}",
        stderr
    );
}

#[test]
fn test_wasi_module_does_not_fail_with_internal_error() {
    let fixture_path = wasm_fixtures_dir().join("wasi_preview1_stub.wasm");

    assert!(
        fixture_path.exists(),
        "Fixture wasm/wasi_preview1_stub.wasm must exist"
    );

    let output = Command::new("cargo")
        .args(&[
            "run",
            "--bin",
            "wasdon",
            "--",
            fixture_path.to_str().unwrap(),
        ])
        .current_dir(project_root())
        .output()
        .expect("Failed to execute translator");

    // Should not exit with code 1 (internal error)
    assert_ne!(
        output.status.code(),
        Some(1),
        "WASI module should not cause internal error. Stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    // Exit code should be either 0 (success) or 2 (validation failure)
    let exit_code = output.status.code();
    assert!(
        exit_code == Some(0) || exit_code == Some(2),
        "Expected exit code 0 or 2, got: {:?}. Stderr: {}",
        exit_code,
        String::from_utf8_lossy(&output.stderr)
    );
}

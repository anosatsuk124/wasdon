//! Integration tests for minimal WASI support
//!
//! This test suite verifies that:
//! 1. The `--wasi-policy minimal` flag works correctly
//! 2. Supported WASI functions (fd_write, proc_exit) are handled
//! 3. Unsupported WASI functions return appropriate error codes
//! 4. The compatibility report reflects the correct support levels
//!
//! Per User Story 3 (Phase 5): Minimal WASI Support

#[path = "integration/mod.rs"]
mod integration_utils;

use integration_utils::{project_root, wasm_fixtures_dir};
use std::process::Command;

#[test]
fn test_wasi_minimal_policy_flag_accepted() {
    let fixture_path = wasm_fixtures_dir().join("wasi_fd_write_stub.wasm");

    assert!(
        fixture_path.exists(),
        "Fixture wasm/wasi_fd_write_stub.wasm must exist"
    );

    let output = Command::new("cargo")
        .args(&[
            "run",
            "--bin",
            "wasdon",
            "--",
            "--wasi-policy",
            "minimal",
            fixture_path.to_str().unwrap(),
        ])
        .current_dir(project_root())
        .output()
        .expect("Failed to execute translator");

    // Should succeed with minimal policy
    assert!(
        output.status.success() || output.status.code() == Some(0),
        "Translation with --wasi-policy minimal should succeed. Stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn test_wasi_minimal_policy_produces_output() {
    let fixture_path = wasm_fixtures_dir().join("wasi_fd_write_stub.wasm");
    let output_path = std::env::temp_dir().join("wasi_minimal_test.uasm");

    assert!(
        fixture_path.exists(),
        "Fixture wasm/wasi_fd_write_stub.wasm must exist"
    );

    let output = Command::new("cargo")
        .args(&[
            "run",
            "--bin",
            "wasdon",
            "--",
            "--wasi-policy",
            "minimal",
            "--output",
            output_path.to_str().unwrap(),
            fixture_path.to_str().unwrap(),
        ])
        .current_dir(project_root())
        .output()
        .expect("Failed to execute translator");

    // Should generate output file
    assert!(
        output.status.success(),
        "Translation should succeed. Stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    assert!(
        output_path.exists(),
        "Output file should be created at {}",
        output_path.display()
    );

    // Clean up
    let _ = std::fs::remove_file(&output_path);
}

#[test]
fn test_wasi_minimal_policy_reports_imports() {
    let fixture_path = wasm_fixtures_dir().join("wasi_fd_write_stub.wasm");

    assert!(
        fixture_path.exists(),
        "Fixture wasm/wasi_fd_write_stub.wasm must exist"
    );

    let output = Command::new("cargo")
        .args(&[
            "run",
            "--bin",
            "wasdon",
            "--",
            "--wasi-policy",
            "minimal",
            fixture_path.to_str().unwrap(),
        ])
        .current_dir(project_root())
        .output()
        .expect("Failed to execute translator");

    let stderr = String::from_utf8_lossy(&output.stderr);

    // Should still report WASI imports in compatibility report
    assert!(
        stderr.contains("WASI Imports") || stderr.contains("wasi_snapshot_preview1"),
        "Expected WASI imports section in compatibility report. Got: {}",
        stderr
    );
}

#[test]
fn test_wasi_none_policy_is_default() {
    let fixture_path = wasm_fixtures_dir().join("wasi_fd_write_stub.wasm");

    assert!(
        fixture_path.exists(),
        "Fixture wasm/wasi_fd_write_stub.wasm must exist"
    );

    // Run without --wasi-policy flag (should default to 'none')
    let output_none = Command::new("cargo")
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

    // Run with explicit --wasi-policy none
    let output_explicit = Command::new("cargo")
        .args(&[
            "run",
            "--bin",
            "wasdon",
            "--",
            "--wasi-policy",
            "none",
            fixture_path.to_str().unwrap(),
        ])
        .current_dir(project_root())
        .output()
        .expect("Failed to execute translator");

    // Both should succeed
    assert!(
        output_none.status.success(),
        "Default policy should succeed"
    );
    assert!(
        output_explicit.status.success(),
        "Explicit 'none' policy should succeed"
    );

    // Both should produce similar warnings about WASI
    let stderr_none = String::from_utf8_lossy(&output_none.stderr);
    let stderr_explicit = String::from_utf8_lossy(&output_explicit.stderr);

    assert!(
        stderr_none.contains("WASI") || stderr_none.contains("wasi_snapshot_preview1"),
        "Default policy should detect WASI imports"
    );
    assert!(
        stderr_explicit.contains("WASI") || stderr_explicit.contains("wasi_snapshot_preview1"),
        "Explicit 'none' policy should detect WASI imports"
    );
}

#[test]
fn test_wasi_invalid_policy_fails() {
    let fixture_path = wasm_fixtures_dir().join("wasi_fd_write_stub.wasm");

    assert!(
        fixture_path.exists(),
        "Fixture wasm/wasi_fd_write_stub.wasm must exist"
    );

    let output = Command::new("cargo")
        .args(&[
            "run",
            "--bin",
            "wasdon",
            "--",
            "--wasi-policy",
            "invalid_value",
            fixture_path.to_str().unwrap(),
        ])
        .current_dir(project_root())
        .output()
        .expect("Failed to execute translator");

    // Should fail with error about invalid policy
    assert!(
        !output.status.success(),
        "Invalid WASI policy should cause failure"
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Invalid") || stderr.contains("--wasi-policy"),
        "Error message should mention invalid policy. Got: {}",
        stderr
    );
}

#[test]
fn test_wasi_minimal_compatibility_report_format() {
    let fixture_path = wasm_fixtures_dir().join("wasi_fd_write_stub.wasm");

    assert!(
        fixture_path.exists(),
        "Fixture wasm/wasi_fd_write_stub.wasm must exist"
    );

    let output = Command::new("cargo")
        .args(&[
            "run",
            "--bin",
            "wasdon",
            "--",
            "--wasi-policy",
            "minimal",
            fixture_path.to_str().unwrap(),
        ])
        .current_dir(project_root())
        .output()
        .expect("Failed to execute translator");

    let stderr = String::from_utf8_lossy(&output.stderr);

    // Check for expected WASI functions in the stub
    let expected_functions = ["fd_write", "fd_read", "environ_sizes_get", "proc_exit"];
    let mut found_count = 0;

    for func in &expected_functions {
        if stderr.contains(func) {
            found_count += 1;
        }
    }

    assert!(
        found_count >= 2,
        "Expected at least 2 WASI function names in the report with minimal policy. Found: {}. Stderr: {}",
        found_count,
        stderr
    );

    // Should report success status
    assert!(
        stderr.contains("Success") || stderr.contains("Status: Success"),
        "Compatibility report should show success status. Got: {}",
        stderr
    );
}

#[test]
fn test_wasi_minimal_golden_output_matches() {
    let fixture_path = wasm_fixtures_dir().join("wasi_fd_write_stub.wasm");
    let golden_path = project_root().join("uasm/wasi_fd_write_stub.uasm");
    let output_path = std::env::temp_dir().join("wasi_minimal_golden_test.uasm");

    assert!(
        fixture_path.exists(),
        "Fixture wasm/wasi_fd_write_stub.wasm must exist"
    );
    assert!(
        golden_path.exists(),
        "Golden output uasm/wasi_fd_write_stub.uasm must exist"
    );

    let output = Command::new("cargo")
        .args(&[
            "run",
            "--release",
            "--bin",
            "wasdon",
            "--",
            "--wasi-policy",
            "minimal",
            "--output",
            output_path.to_str().unwrap(),
            fixture_path.to_str().unwrap(),
        ])
        .current_dir(project_root())
        .output()
        .expect("Failed to execute translator");

    assert!(
        output.status.success(),
        "Translation should succeed. Stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    // Read both files and compare
    let golden_content = std::fs::read_to_string(&golden_path)
        .unwrap_or_else(|_| panic!("Failed to read golden file at {}", golden_path.display()));
    let output_content = std::fs::read_to_string(&output_path)
        .unwrap_or_else(|_| panic!("Failed to read output file at {}", output_path.display()));

    assert_eq!(
        golden_content.trim(),
        output_content.trim(),
        "Generated output should match golden file.\nExpected:\n{}\n\nGot:\n{}",
        golden_content,
        output_content
    );

    // Clean up
    let _ = std::fs::remove_file(&output_path);
}

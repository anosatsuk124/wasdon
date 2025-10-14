//! Integration test for bulk memory feature detection
//!
//! This test verifies that the translator:
//! 1. Exits with status code 2 when encountering unsupported bulk-memory operations
//! 2. Produces actionable diagnostic messages
//!
//! Per User Story 2 (FR-004): "Return exit code 2 for validation failures"

#[path = "integration/mod.rs"]
mod integration_utils;

use integration_utils::{project_root, wasm_fixtures_dir};
use std::process::Command;

#[test]
fn test_bulk_memory_exits_with_validation_failure() {
    let fixture_path = wasm_fixtures_dir().join("unsupported_bulk_memory.wasm");

    // Ensure the fixture exists
    assert!(
        fixture_path.exists(),
        "Fixture wasm/unsupported_bulk_memory.wasm must exist"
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

    // Assert exit code is 2 (validation failure)
    assert_eq!(
        output.status.code(),
        Some(2),
        "Expected exit code 2 for unsupported bulk-memory operations. Stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    // Assert that diagnostic output contains useful information
    let stderr = String::from_utf8_lossy(&output.stderr);

    // Check for compatibility report
    assert!(
        stderr.contains("Compatibility Report") || stderr.contains("status"),
        "Expected compatibility report in stderr. Got: {}",
        stderr
    );

    // Check for validation failure indication
    assert!(
        stderr.contains("ValidationFailure")
            || stderr.contains("validation_failure")
            || stderr.contains("unsupported"),
        "Expected validation failure message in diagnostics. Got: {}",
        stderr
    );
}

#[test]
fn test_bulk_memory_diagnostic_mentions_feature() {
    let fixture_path = wasm_fixtures_dir().join("unsupported_bulk_memory.wasm");

    assert!(
        fixture_path.exists(),
        "Fixture wasm/unsupported_bulk_memory.wasm must exist"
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

    // The diagnostic should mention something about bulk memory or the specific operations
    // This test will initially fail until we implement proper detection
    assert!(
        stderr.contains("bulk")
            || stderr.contains("memory.fill")
            || stderr.contains("memory.copy")
            || stderr.contains("FC"), // FC is the opcode prefix for bulk memory instructions
        "Expected diagnostic to mention bulk-memory operations. Got: {}",
        stderr
    );
}

//! Numeric/control integration tests
//!
//! Validates that the numeric feature profile lowers core integer
//! operations (`i32.const`, `global.get`, `i32.store`, `i32.load`, `return`)
//! into deterministic Udon assembly matching the committed golden output.

#[path = "integration/mod.rs"]
mod integration_utils;

use integration_utils::{assert_uasm_eq, project_root, uasm_golden_dir, wasm_fixtures_dir};
use std::fs;
use std::process::Command;

#[test]
fn test_numeric_profile_generates_golden_output() {
    let wasm_path = wasm_fixtures_dir().join("core_numeric_suite.wasm");
    let golden_path = uasm_golden_dir().join("core_numeric_suite.uasm");
    assert!(
        wasm_path.exists(),
        "Fixture wasm/core_numeric_suite.wasm must exist"
    );
    assert!(
        golden_path.exists(),
        "Golden uasm/core_numeric_suite.uasm must exist"
    );

    let output_path = project_root().join("target/core_numeric_suite.uasm");
    let output = Command::new("cargo")
        .args(&[
            "run",
            "--release",
            "--bin",
            "wasdon",
            "--",
            "--feature-profile",
            "numeric",
            wasm_path.to_str().unwrap(),
            "--output",
            output_path.to_str().unwrap(),
        ])
        .current_dir(project_root())
        .output()
        .expect("Failed to execute translator via cargo run");

    assert_eq!(
        output.status.code(),
        Some(0),
        "Translator should succeed with numeric profile. Stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let actual = fs::read_to_string(&output_path).expect("Failed to read translator output");
    let expected =
        fs::read_to_string(&golden_path).expect("Failed to read core_numeric_suite golden file");

    assert_uasm_eq(&expected, &actual, "core_numeric_suite (numeric profile)");
}

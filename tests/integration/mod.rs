//! Integration test harness for translator scenarios
//!
//! This module provides shared utilities for testing end-to-end
//! WASM to Udon assembly translation workflows.

use std::path::{Path, PathBuf};

/// Helper function to get the project root directory
pub fn project_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// Helper function to get the wasm fixtures directory
pub fn wasm_fixtures_dir() -> PathBuf {
    project_root().join("wasm")
}

/// Helper function to get the uasm golden outputs directory
pub fn uasm_golden_dir() -> PathBuf {
    project_root().join("uasm")
}

/// Compare two strings line-by-line and return a detailed diff message
pub fn assert_uasm_eq(expected: &str, actual: &str, fixture_name: &str) {
    if expected != actual {
        let expected_lines: Vec<&str> = expected.lines().collect();
        let actual_lines: Vec<&str> = actual.lines().collect();

        let mut diff = String::from("UASM output mismatch for ");
        diff.push_str(fixture_name);
        diff.push_str(":\n\n");

        let max_lines = expected_lines.len().max(actual_lines.len());
        for i in 0..max_lines {
            let exp_line = expected_lines.get(i).unwrap_or(&"<missing>");
            let act_line = actual_lines.get(i).unwrap_or(&"<missing>");

            if exp_line != act_line {
                diff.push_str(&format!("Line {}:\n", i + 1));
                diff.push_str(&format!("  Expected: {}\n", exp_line));
                diff.push_str(&format!("  Actual:   {}\n", act_line));
            }
        }

        panic!("{}", diff);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_project_root_exists() {
        let root = project_root();
        assert!(root.exists(), "Project root should exist");
        assert!(
            root.join("Cargo.toml").exists(),
            "Cargo.toml should exist in project root"
        );
    }

    #[test]
    fn test_wasm_fixtures_dir_exists() {
        let wasm_dir = wasm_fixtures_dir();
        assert!(wasm_dir.exists(), "wasm/ directory should exist");
    }

    #[test]
    fn test_uasm_golden_dir_exists() {
        let uasm_dir = uasm_golden_dir();
        assert!(uasm_dir.exists(), "uasm/ directory should exist");
    }
}

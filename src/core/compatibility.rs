//! Compatibility report generation and diagnostics
//!
//! This module provides the `CompatibilityReport` structure for capturing
//! translation outcomes, unsupported features, WASI imports, and warnings.

use alloc::{
    collections::BTreeMap,
    string::{String, ToString},
    vec::Vec,
};

use super::translation_run::RunStatus;

/// Compatibility report status
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportStatus {
    /// Translation succeeded
    Success,
    /// Validation failure (unsupported features)
    ValidationFailure,
    /// Internal error occurred
    InternalError,
}

impl From<RunStatus> for ReportStatus {
    fn from(status: RunStatus) -> Self {
        match status {
            RunStatus::Succeeded => ReportStatus::Success,
            RunStatus::ValidationError => ReportStatus::ValidationFailure,
            RunStatus::InternalError | RunStatus::Pending | RunStatus::Processing => {
                ReportStatus::InternalError
            }
        }
    }
}

/// Execution summary accompanying each translation
#[derive(Debug)]
pub struct CompatibilityReport {
    /// Report status (success, validation_failure, internal_error)
    pub status: ReportStatus,
    /// Wall-clock duration in milliseconds
    pub runtime_ms: u64,
    /// Specific WASM features that blocked translation
    pub unsupported_features: Vec<String>,
    /// Identified WASI symbols flagged for future work
    pub wasi_imports: Vec<String>,
    /// Performance hints, large memory initializers, deterministic risk notes
    pub warnings: Vec<String>,
    /// Module → functions dictionary for quick auditing
    pub imports_summary: BTreeMap<String, Vec<String>>,
    /// Paths to generated .uasm files or temporary directories
    pub outputs: BTreeMap<String, String>,
}

impl CompatibilityReport {
    /// Create a new compatibility report with the given status and timing
    pub fn new(status: ReportStatus, runtime_ms: u64) -> Self {
        Self {
            status,
            runtime_ms,
            unsupported_features: Vec::new(),
            wasi_imports: Vec::new(),
            warnings: Vec::new(),
            imports_summary: BTreeMap::new(),
            outputs: BTreeMap::new(),
        }
    }

    /// Add an unsupported feature diagnostic
    pub fn add_unsupported_feature(&mut self, feature: String) {
        self.unsupported_features.push(feature);
        // Auto-transition to validation failure when unsupported features are present
        if self.status == ReportStatus::Success {
            self.status = ReportStatus::ValidationFailure;
        }
    }

    /// Add a WASI import detection
    pub fn add_wasi_import(&mut self, import: String) {
        self.wasi_imports.push(import);
    }

    /// Add a warning message
    pub fn add_warning(&mut self, warning: String) {
        self.warnings.push(warning);
    }

    /// Record an import from a module
    pub fn add_import(&mut self, module: String, function: String) {
        self.imports_summary
            .entry(module)
            .or_insert_with(Vec::new)
            .push(function);
    }

    /// Record an output file path
    pub fn add_output(&mut self, key: String, path: String) {
        self.outputs.insert(key, path);
    }

    /// Check if there are any unsupported features
    pub fn has_unsupported_features(&self) -> bool {
        !self.unsupported_features.is_empty()
    }

    /// Check if there are any WASI imports
    pub fn has_wasi_imports(&self) -> bool {
        !self.wasi_imports.is_empty()
    }

    /// Validate that status aligns with unsupported features
    pub fn validate(&mut self) {
        // Validation rule: status must be validation_failure when unsupported_features is non-empty
        if self.has_unsupported_features() && self.status != ReportStatus::ValidationFailure {
            self.status = ReportStatus::ValidationFailure;
        }

        // Add follow-up recommendation when WASI imports are detected
        if self.has_wasi_imports() && !self.warnings.iter().any(|w| w.contains("WASI")) {
            self.add_warning(
                "WASI imports detected. Consider reviewing docs/wasi-roadmap.md for future support plans.".to_string(),
            );
        }
    }

    /// Format the report as a human-readable string
    pub fn format_report(&self) -> String {
        let mut report = String::from("=== Compatibility Report ===\n");

        report.push_str(&alloc::format!("Status: {:?}\n", self.status));
        report.push_str(&alloc::format!("Runtime: {}ms\n\n", self.runtime_ms));

        if !self.unsupported_features.is_empty() {
            report.push_str("Unsupported Features:\n");
            for feature in &self.unsupported_features {
                report.push_str(&alloc::format!("  - {}\n", feature));
            }
            report.push('\n');
        }

        if !self.wasi_imports.is_empty() {
            report.push_str("WASI Imports:\n");
            for import in &self.wasi_imports {
                report.push_str(&alloc::format!("  - {}\n", import));
            }
            report.push('\n');
        }

        if !self.warnings.is_empty() {
            report.push_str("Warnings:\n");
            for warning in &self.warnings {
                report.push_str(&alloc::format!("  - {}\n", warning));
            }
            report.push('\n');
        }

        if !self.imports_summary.is_empty() {
            report.push_str("Imports Summary:\n");
            for (module, functions) in &self.imports_summary {
                report.push_str(&alloc::format!(
                    "  {}: {} function(s)\n",
                    module,
                    functions.len()
                ));
            }
            report.push('\n');
        }

        if !self.outputs.is_empty() {
            report.push_str("Outputs:\n");
            for (key, path) in &self.outputs {
                report.push_str(&alloc::format!("  {}: {}\n", key, path));
            }
        }

        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compatibility_report_creation() {
        let report = CompatibilityReport::new(ReportStatus::Success, 100);
        assert_eq!(report.status, ReportStatus::Success);
        assert_eq!(report.runtime_ms, 100);
        assert!(report.unsupported_features.is_empty());
    }

    #[test]
    fn test_add_unsupported_feature_changes_status() {
        let mut report = CompatibilityReport::new(ReportStatus::Success, 100);
        report.add_unsupported_feature("bulk-memory".to_string());

        assert_eq!(report.status, ReportStatus::ValidationFailure);
        assert!(report.has_unsupported_features());
    }

    #[test]
    fn test_validate_aligns_status_with_features() {
        let mut report = CompatibilityReport::new(ReportStatus::Success, 100);
        report.unsupported_features.push("simd".to_string());

        // Before validation, status might be inconsistent
        assert_eq!(report.status, ReportStatus::Success);

        report.validate();

        // After validation, status must align
        assert_eq!(report.status, ReportStatus::ValidationFailure);
    }

    #[test]
    fn test_wasi_detection_adds_warning() {
        let mut report = CompatibilityReport::new(ReportStatus::Success, 100);
        report.add_wasi_import("wasi_snapshot_preview1::fd_write".to_string());

        assert!(report.has_wasi_imports());

        report.validate();

        assert!(report.warnings.iter().any(|w| w.contains("WASI")));
    }

    #[test]
    fn test_imports_summary() {
        let mut report = CompatibilityReport::new(ReportStatus::Success, 100);
        report.add_import("env".to_string(), "memory".to_string());
        report.add_import("env".to_string(), "log".to_string());
        report.add_import("wasi".to_string(), "fd_write".to_string());

        assert_eq!(report.imports_summary.len(), 2);
        assert_eq!(report.imports_summary.get("env").unwrap().len(), 2);
        assert_eq!(report.imports_summary.get("wasi").unwrap().len(), 1);
    }

    #[test]
    fn test_format_report() {
        let mut report = CompatibilityReport::new(ReportStatus::Success, 150);
        report.add_warning("Large memory initializer detected".to_string());
        report.add_output("uasm".to_string(), "/tmp/output.uasm".to_string());

        let formatted = report.format_report();
        assert!(formatted.contains("Status: Success"));
        assert!(formatted.contains("Runtime: 150ms"));
        assert!(formatted.contains("Large memory initializer"));
        assert!(formatted.contains("/tmp/output.uasm"));
    }

    // T019: Test unsupported features rendering
    #[test]
    fn test_multiple_unsupported_features_rendering() {
        let mut report = CompatibilityReport::new(ReportStatus::ValidationFailure, 100);
        report.add_unsupported_feature("bulk-memory operations (memory.fill)".to_string());
        report.add_unsupported_feature("bulk-memory operations (memory.copy)".to_string());
        report.add_unsupported_feature("SIMD instructions".to_string());

        let formatted = report.format_report();

        // Verify all features are listed in the output
        assert!(formatted.contains("Unsupported Features:"));
        assert!(formatted.contains("bulk-memory operations (memory.fill)"));
        assert!(formatted.contains("bulk-memory operations (memory.copy)"));
        assert!(formatted.contains("SIMD instructions"));
        assert!(formatted.contains("ValidationFailure"));
    }

    // T019: Test that diagnostics include actionable information
    #[test]
    fn test_diagnostic_message_format() {
        let mut report = CompatibilityReport::new(ReportStatus::ValidationFailure, 75);
        report.add_unsupported_feature(
            "Instruction 0xFC 0x08 (memory.fill) is not supported in Udon assembly".to_string(),
        );

        let formatted = report.format_report();

        // Verify the diagnostic is actionable (includes instruction name and context)
        assert!(formatted.contains("memory.fill"));
        assert!(formatted.contains("not supported"));
        assert_eq!(report.status, ReportStatus::ValidationFailure);
    }

    // T019: Test mitigation guidance via warnings
    #[test]
    fn test_mitigation_guidance_in_warnings() {
        let mut report = CompatibilityReport::new(ReportStatus::ValidationFailure, 50);
        report.add_unsupported_feature("bulk-memory extension".to_string());
        report.add_warning(
            "Mitigation: Recompile WASM without bulk-memory proposal enabled".to_string(),
        );

        let formatted = report.format_report();

        // Verify mitigation guidance is present
        assert!(formatted.contains("Warnings:"));
        assert!(formatted.contains("Mitigation:"));
        assert!(formatted.contains("bulk-memory proposal"));
    }

    // T019: Test that status is always ValidationFailure when unsupported features exist
    #[test]
    fn test_status_consistency_with_unsupported_features() {
        let mut report = CompatibilityReport::new(ReportStatus::Success, 100);

        // Add unsupported feature
        report
            .unsupported_features
            .push("reference-types".to_string());

        // Status should be inconsistent before validation
        assert_eq!(report.status, ReportStatus::Success);
        assert!(report.has_unsupported_features());

        // Validate should fix the inconsistency
        report.validate();
        assert_eq!(report.status, ReportStatus::ValidationFailure);
    }

    // T019: Test format_report for validation failure with empty features list
    #[test]
    fn test_validation_failure_without_features() {
        let report = CompatibilityReport::new(ReportStatus::ValidationFailure, 100);

        let formatted = report.format_report();

        // Should show ValidationFailure status even without explicit features
        assert!(formatted.contains("ValidationFailure"));
        // Should NOT have "Unsupported Features:" section when list is empty
        assert!(!formatted.contains("Unsupported Features:"));
    }

    // T026: Test WASI detection and reporting
    #[test]
    fn test_multiple_wasi_imports() {
        let mut report = CompatibilityReport::new(ReportStatus::Success, 100);
        report.add_wasi_import("wasi_snapshot_preview1::fd_write".to_string());
        report.add_wasi_import("wasi_snapshot_preview1::fd_read".to_string());
        report.add_wasi_import("wasi_snapshot_preview1::proc_exit".to_string());

        assert_eq!(report.wasi_imports.len(), 3);
        assert!(report.has_wasi_imports());

        let formatted = report.format_report();
        assert!(formatted.contains("WASI Imports:"));
        assert!(formatted.contains("fd_write"));
        assert!(formatted.contains("fd_read"));
        assert!(formatted.contains("proc_exit"));
    }

    // T026: Test that WASI detection doesn't change success status
    #[test]
    fn test_wasi_imports_dont_fail_translation() {
        let mut report = CompatibilityReport::new(ReportStatus::Success, 100);
        report.add_wasi_import("wasi_snapshot_preview1::fd_write".to_string());

        // WASI imports should not change status to failure
        assert_eq!(report.status, ReportStatus::Success);

        report.validate();

        // Status should still be success after validation
        assert_eq!(report.status, ReportStatus::Success);
    }

    // T026: Test WASI warning is added only once
    #[test]
    fn test_wasi_warning_added_once() {
        let mut report = CompatibilityReport::new(ReportStatus::Success, 100);
        report.add_wasi_import("wasi_snapshot_preview1::fd_write".to_string());
        report.add_wasi_import("wasi_snapshot_preview1::fd_read".to_string());

        report.validate();

        // Count how many warnings mention WASI
        let wasi_warning_count = report
            .warnings
            .iter()
            .filter(|w| w.contains("WASI"))
            .count();

        // Should only add one warning even with multiple WASI imports
        assert_eq!(wasi_warning_count, 1);
    }

    // T026: Test WASI warning content
    #[test]
    fn test_wasi_warning_mentions_roadmap() {
        let mut report = CompatibilityReport::new(ReportStatus::Success, 100);
        report.add_wasi_import("wasi_snapshot_preview1::environ_sizes_get".to_string());

        report.validate();

        let has_roadmap_ref = report
            .warnings
            .iter()
            .any(|w| w.contains("wasi-roadmap") || w.contains("WASI"));

        assert!(
            has_roadmap_ref,
            "WASI warning should mention roadmap or WASI support plans"
        );
    }

    // T026: Test imports summary with WASI
    #[test]
    fn test_imports_summary_with_wasi() {
        let mut report = CompatibilityReport::new(ReportStatus::Success, 100);
        report.add_import("wasi_snapshot_preview1".to_string(), "fd_write".to_string());
        report.add_import("wasi_snapshot_preview1".to_string(), "fd_read".to_string());
        report.add_import("env".to_string(), "memory".to_string());

        assert_eq!(report.imports_summary.len(), 2);
        assert_eq!(
            report
                .imports_summary
                .get("wasi_snapshot_preview1")
                .unwrap()
                .len(),
            2
        );

        let formatted = report.format_report();
        assert!(formatted.contains("Imports Summary:"));
        assert!(formatted.contains("wasi_snapshot_preview1: 2 function(s)"));
    }
}

// WASI Host Adapter for minimal WASI support
//
// This module provides minimal WASI support for the Wasdon translator,
// focusing on fd_write and proc_exit as outlined in the WASI roadmap.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// Support level for WASI functions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasiSupportLevel {
    /// Function is not supported at all
    Unsupported,
    /// Function is detected and reported in diagnostics only
    DiagnosticOnly,
    /// Minimal support with basic functionality
    Minimal,
    /// Full support with complete semantics
    Full,
}

impl WasiSupportLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            WasiSupportLevel::Unsupported => "unsupported",
            WasiSupportLevel::DiagnosticOnly => "diagnostic_only",
            WasiSupportLevel::Minimal => "minimal",
            WasiSupportLevel::Full => "full",
        }
    }
}

/// Return strategy for WASI functions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasiReturnStrategy {
    /// Return success (0 or equivalent)
    Ok,
    /// Return error code
    ErrorCode,
    /// Panic or terminate
    Panic,
}

/// WASI policy for translation
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasiPolicy {
    /// No WASI support - all imports are diagnostic only
    None,
    /// Minimal WASI support (fd_write, proc_exit)
    Minimal,
}

impl Default for WasiPolicy {
    fn default() -> Self {
        WasiPolicy::None
    }
}

impl WasiPolicy {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "none" => Some(WasiPolicy::None),
            "minimal" => Some(WasiPolicy::Minimal),
            _ => None,
        }
    }
}

/// Represents a WASI function import and its host-side behavior
#[derive(Debug, Clone)]
pub struct WasiHostAdapter {
    /// WASI namespace (e.g., "wasi_snapshot_preview1")
    pub module: String,
    /// Function name (e.g., "fd_write", "proc_exit")
    pub function: String,
    /// Support level
    pub support_level: WasiSupportLevel,
    /// Udon/Unity binding (e.g., "UnityEngine.Debug.Log")
    pub udon_binding: Option<String>,
    /// Return strategy
    pub return_strategy: WasiReturnStrategy,
    /// Side effects description
    pub side_effects: Vec<String>,
}

impl WasiHostAdapter {
    /// Create a new WASI host adapter
    pub fn new(
        module: String,
        function: String,
        support_level: WasiSupportLevel,
        udon_binding: Option<String>,
        return_strategy: WasiReturnStrategy,
        side_effects: Vec<String>,
    ) -> Self {
        Self {
            module,
            function,
            support_level,
            udon_binding,
            return_strategy,
            side_effects,
        }
    }

    /// Create an adapter for fd_write with minimal support
    pub fn fd_write_minimal() -> Self {
        Self {
            module: "wasi_snapshot_preview1".to_string(),
            function: "fd_write".to_string(),
            support_level: WasiSupportLevel::Minimal,
            udon_binding: Some("UnityEngine.Debug.Log".to_string()),
            return_strategy: WasiReturnStrategy::Ok,
            side_effects: vec![
                "Logs output to Unity console".to_string(),
                "Non-deterministic timing".to_string(),
            ],
        }
    }

    /// Create an adapter for fd_read with diagnostic-only support
    pub fn fd_read_diagnostic() -> Self {
        Self {
            module: "wasi_snapshot_preview1".to_string(),
            function: "fd_read".to_string(),
            support_level: WasiSupportLevel::DiagnosticOnly,
            udon_binding: None,
            return_strategy: WasiReturnStrategy::ErrorCode,
            side_effects: vec!["Not implemented - returns error code".to_string()],
        }
    }

    /// Create an adapter for proc_exit with minimal support
    pub fn proc_exit_minimal() -> Self {
        Self {
            module: "wasi_snapshot_preview1".to_string(),
            function: "proc_exit".to_string(),
            support_level: WasiSupportLevel::Minimal,
            udon_binding: Some("UnityEngine.Debug.LogWarning".to_string()),
            return_strategy: WasiReturnStrategy::Ok,
            side_effects: vec![
                "Logs termination to Unity console".to_string(),
                "Does not actually terminate execution".to_string(),
            ],
        }
    }

    /// Create an adapter for environ_sizes_get with diagnostic-only support
    pub fn environ_sizes_get_diagnostic() -> Self {
        Self {
            module: "wasi_snapshot_preview1".to_string(),
            function: "environ_sizes_get".to_string(),
            support_level: WasiSupportLevel::DiagnosticOnly,
            udon_binding: None,
            return_strategy: WasiReturnStrategy::ErrorCode,
            side_effects: vec!["Not implemented - returns error code".to_string()],
        }
    }

    /// Get adapter for a given WASI function based on policy
    pub fn for_function(module: &str, function: &str, policy: WasiPolicy) -> Self {
        if module != "wasi_snapshot_preview1" {
            return Self::unsupported(module, function);
        }

        match policy {
            WasiPolicy::None => Self::diagnostic_only(module, function),
            WasiPolicy::Minimal => match function {
                "fd_write" => Self::fd_write_minimal(),
                "proc_exit" => Self::proc_exit_minimal(),
                "fd_read" => Self::fd_read_diagnostic(),
                "environ_sizes_get" => Self::environ_sizes_get_diagnostic(),
                _ => Self::diagnostic_only(module, function),
            },
        }
    }

    /// Create a diagnostic-only adapter for any function
    fn diagnostic_only(module: &str, function: &str) -> Self {
        Self {
            module: module.to_string(),
            function: function.to_string(),
            support_level: WasiSupportLevel::DiagnosticOnly,
            udon_binding: None,
            return_strategy: WasiReturnStrategy::ErrorCode,
            side_effects: vec!["Detected but not implemented".to_string()],
        }
    }

    /// Create an unsupported adapter
    fn unsupported(module: &str, function: &str) -> Self {
        Self {
            module: module.to_string(),
            function: function.to_string(),
            support_level: WasiSupportLevel::Unsupported,
            udon_binding: None,
            return_strategy: WasiReturnStrategy::ErrorCode,
            side_effects: vec![],
        }
    }

    /// Check if this adapter has any implementation (not just diagnostic)
    pub fn has_implementation(&self) -> bool {
        matches!(
            self.support_level,
            WasiSupportLevel::Minimal | WasiSupportLevel::Full
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fd_write_minimal() {
        let adapter = WasiHostAdapter::fd_write_minimal();
        assert_eq!(adapter.module, "wasi_snapshot_preview1");
        assert_eq!(adapter.function, "fd_write");
        assert_eq!(adapter.support_level, WasiSupportLevel::Minimal);
        assert!(adapter.has_implementation());
    }

    #[test]
    fn test_proc_exit_minimal() {
        let adapter = WasiHostAdapter::proc_exit_minimal();
        assert_eq!(adapter.module, "wasi_snapshot_preview1");
        assert_eq!(adapter.function, "proc_exit");
        assert_eq!(adapter.support_level, WasiSupportLevel::Minimal);
        assert!(adapter.has_implementation());
    }

    #[test]
    fn test_for_function_minimal_policy() {
        let adapter = WasiHostAdapter::for_function(
            "wasi_snapshot_preview1",
            "fd_write",
            WasiPolicy::Minimal,
        );
        assert_eq!(adapter.support_level, WasiSupportLevel::Minimal);
        assert!(adapter.has_implementation());
    }

    #[test]
    fn test_for_function_none_policy() {
        let adapter =
            WasiHostAdapter::for_function("wasi_snapshot_preview1", "fd_write", WasiPolicy::None);
        assert_eq!(adapter.support_level, WasiSupportLevel::DiagnosticOnly);
        assert!(!adapter.has_implementation());
    }

    #[test]
    fn test_wasi_policy_from_str() {
        assert_eq!(WasiPolicy::from_str("none"), Some(WasiPolicy::None));
        assert_eq!(WasiPolicy::from_str("minimal"), Some(WasiPolicy::Minimal));
        assert_eq!(WasiPolicy::from_str("invalid"), None);
    }

    #[test]
    fn test_support_level_as_str() {
        assert_eq!(WasiSupportLevel::Unsupported.as_str(), "unsupported");
        assert_eq!(WasiSupportLevel::DiagnosticOnly.as_str(), "diagnostic_only");
        assert_eq!(WasiSupportLevel::Minimal.as_str(), "minimal");
        assert_eq!(WasiSupportLevel::Full.as_str(), "full");
    }
}

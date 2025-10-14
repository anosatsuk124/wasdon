//! Translation run lifecycle management
//!
//! This module defines the `TranslationRun` struct which captures metadata
//! and outcomes for a single translator CLI invocation.

use alloc::string::String;

/// Execution mode indicating input format
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionMode {
    /// Binary WASM input (.wasm)
    Binary,
    /// Text format input (.wat)
    Text,
}

/// Exit code mapping per FR-003 specification
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ExitCode {
    /// Success (0)
    Success = 0,
    /// Internal error / unexpected panic (1)
    InternalError = 1,
    /// Validation failure / unsupported feature (2)
    ValidationFailure = 2,
}

impl From<ExitCode> for i32 {
    fn from(code: ExitCode) -> i32 {
        code as i32
    }
}

/// Translation run status
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStatus {
    /// Processing in progress
    Pending,
    /// Sections being parsed
    Processing,
    /// Translation succeeded
    Succeeded,
    /// Validation error (unsupported WASM feature)
    ValidationError,
    /// Internal error (unexpected panic/bug)
    InternalError,
}

impl RunStatus {
    /// Map status to corresponding exit code
    pub fn to_exit_code(&self) -> ExitCode {
        match self {
            RunStatus::Succeeded => ExitCode::Success,
            RunStatus::ValidationError => ExitCode::ValidationFailure,
            RunStatus::InternalError | RunStatus::Pending | RunStatus::Processing => {
                ExitCode::InternalError
            }
        }
    }
}

/// Represents a single invocation of the translator CLI
#[derive(Debug)]
pub struct TranslationRun {
    /// Unique identifier for logs and compatibility summaries
    pub run_id: String,
    /// Input format detection
    pub execution_mode: ExecutionMode,
    /// Current run status
    pub status: RunStatus,
    /// Final exit code (computed from status)
    pub exit_code: ExitCode,
    /// Wall-clock duration in milliseconds
    pub timing_ms: u64,
}

impl TranslationRun {
    /// Create a new translation run with the given ID and execution mode
    pub fn new(run_id: String, execution_mode: ExecutionMode) -> Self {
        Self {
            run_id,
            execution_mode,
            status: RunStatus::Pending,
            exit_code: ExitCode::InternalError, // Default until finalized
            timing_ms: 0,
        }
    }

    /// Transition to processing state
    pub fn start_processing(&mut self) {
        self.status = RunStatus::Processing;
    }

    /// Mark run as succeeded
    pub fn mark_success(&mut self) {
        self.status = RunStatus::Succeeded;
        self.exit_code = ExitCode::Success;
    }

    /// Mark run as validation failure
    pub fn mark_validation_failure(&mut self) {
        self.status = RunStatus::ValidationError;
        self.exit_code = ExitCode::ValidationFailure;
    }

    /// Mark run as internal error
    pub fn mark_internal_error(&mut self) {
        self.status = RunStatus::InternalError;
        self.exit_code = ExitCode::InternalError;
    }

    /// Record timing duration
    pub fn record_timing(&mut self, duration_ms: u64) {
        self.timing_ms = duration_ms;
    }

    /// Finalize the run and ensure exit code matches status
    pub fn finalize(&mut self) {
        self.exit_code = self.status.to_exit_code();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_translation_run_lifecycle() {
        let mut run = TranslationRun::new("test-run-1".into(), ExecutionMode::Binary);
        assert_eq!(run.status, RunStatus::Pending);

        run.start_processing();
        assert_eq!(run.status, RunStatus::Processing);

        run.mark_success();
        assert_eq!(run.status, RunStatus::Succeeded);
        assert_eq!(run.exit_code, ExitCode::Success);
    }

    #[test]
    fn test_exit_code_mapping() {
        assert_eq!(RunStatus::Succeeded.to_exit_code(), ExitCode::Success);
        assert_eq!(
            RunStatus::ValidationError.to_exit_code(),
            ExitCode::ValidationFailure
        );
        assert_eq!(
            RunStatus::InternalError.to_exit_code(),
            ExitCode::InternalError
        );
    }

    #[test]
    fn test_exit_code_conversion() {
        assert_eq!(i32::from(ExitCode::Success), 0);
        assert_eq!(i32::from(ExitCode::InternalError), 1);
        assert_eq!(i32::from(ExitCode::ValidationFailure), 2);
    }

    #[test]
    fn test_finalize_aligns_exit_code() {
        let mut run = TranslationRun::new("test-run-2".into(), ExecutionMode::Text);
        run.mark_validation_failure();
        run.finalize();

        assert_eq!(run.exit_code, ExitCode::ValidationFailure);
        assert_eq!(i32::from(run.exit_code), 2);
    }
}

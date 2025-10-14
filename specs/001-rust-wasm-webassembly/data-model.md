# Data Model

## Entity: TranslationRun
- **Description**: Represents a single invocation of the translator CLI for one WASM input.
- **Fields**:
  - `run_id` (string, generated): Unique identifier used in logs and compatibility summaries.
  - `input_module` (WebAssemblyModule): Source artifact metadata and decoded sections.
  - `output_artifact` (UdonAssemblyArtifact, optional): Present only when translation succeeds.
  - `compatibility_report` (CompatibilityReport): Always produced; captures diagnostics even on failure.
  - `execution_mode` (enum: `binary`, `text`): Indicates whether the input was `.wasm` or `.wat`.
  - `exit_code` (enum: `0`, `1`, `2`): Conforms to FR-003 success, internal error, or validation failure outcomes.
  - `timing_ms` (integer): Wall-clock duration for translation, used for performance tracking.
- **Relationships**: One-to-one with `WebAssemblyModule`; optional one-to-one with `UdonAssemblyArtifact` when successful.
- **Validation Rules**:
  - `exit_code` must align with final report status (success => `0`, validation failure => `2`, internal error => `1`).
  - `execution_mode` inferred from input extension; `.wat` inputs require preprocessing before parsing.
  - `timing_ms` recorded for both successful and failed runs to support regression detection.
- **State Transitions**:
  - `Pending` (inputs validated) → `Processing` (sections parsed) → `Succeeded` or `Failed` (report finalized).
  - `Failed` splits into `ValidationError` (unsupported WASM feature) or `InternalError` (unexpected panic/bug).

## Entity: WebAssemblyModule
- **Description**: Parsed representation of the incoming WASM or WAT artifact.
- **Fields**:
  - `path` (absolute path string): Filesystem location supplied to the CLI.
  - `format` (enum: `binary`, `text`): Drives preprocessing (WAT -> binary) and CLI messaging.
  - `imports` (list of `ImportEntry`): Module/function names plus type signatures.
  - `exports` (list of `ExportEntry`): Functions, globals, and memories exposed.
  - `memories` (list of `MemoryDescriptor`): Minimum/maximum pages, shared flag.
  - `globals` (list of `GlobalDescriptor`): Mutability, value type, initializer expression.
  - `functions` (list of `FunctionDescriptor`): Signatures plus ordered operator streams.
- **Relationships**: Owned by `TranslationRun`; supplies data to `UdonAssemblyArtifact` builder.
- **Validation Rules**:
  - Maximum of one memory for MVP (edge-case requirement); additional memories trigger validation failure.
  - Linear memory initializers ≥1 MiB must add a warning to the compatibility report.
  - WASI imports detected via module names (`wasi_snapshot_preview1`, etc.) recorded for planning.

## Entity: UdonAssemblyArtifact
- **Description**: Structured representation of the `.uasm` output, including data and code sections.
- **Fields**:
  - `data_section` (DataSection): Collection of variables (`UdonVariable`) with types and initial values.
  - `code_section` (CodeSection): Map of labels to ordered instruction blocks (`UdonInstructionBlock`).
  - `exports` (list of `ExportLabel`): Exported entry points (e.g., `_start`, `hello`).
  - `diagnostics` (list of `Diagnostic`): Non-blocking warnings emitted during generation.
  - `serialized` (string): Final deterministic `.uasm` text used for golden comparisons.
- **Relationships**: Created from `WebAssemblyModule` and persisted in `TranslationRun`; consumed by regression tests.
- **Validation Rules**:
  - `serialized` must be byte-identical across runs for the same input.
  - Every exported function in the WASM module must map to a label in `exports` or raise a validation error.
  - Constructor and extern call sequences must align with VRChat Udon API naming conventions.

## Entity: CompatibilityReport
- **Description**: Execution summary accompanying each translation.
- **Fields**:
  - `status` (enum: `success`, `validation_failure`, `internal_error`): Mirrors `TranslationRun.exit_code` mapping.
  - `unsupported_features` (list of strings): Specific WASM features that blocked translation.
  - `wasi_imports` (list of strings): Identified WASI symbols flagged for future work.
  - `warnings` (list of strings): Performance hints, large memory initializers, deterministic risk notes.
  - `imports_summary` (map): Module → functions dictionary for quick auditing.
  - `outputs` (map): Paths to generated `.uasm` files or temporary directories used in the run.
  - `runtime_ms` (integer): Mirrors `TranslationRun.timing_ms` for quick reference in the report itself.
- **Relationships**: Belongs to `TranslationRun`; referenced by CLI for user messaging and future dashboards.
- **Validation Rules**:
  - `status` must be `validation_failure` whenever `unsupported_features` is non-empty.
  - When `wasi_imports` is non-empty, a follow-up recommendation must be included in `warnings`.
  - `runtime_ms` captured even on failure for observability.

## State Transitions Summary
- `TranslationRun` orchestrates the lifecycle: once inputs pass validation, parsing populates `WebAssemblyModule`; successful interpretation creates `UdonAssemblyArtifact`; regardless of outcome, `CompatibilityReport` finalizes the run.
- Failed runs skip artifact creation but still emit `CompatibilityReport` with corrective guidance, enabling automation to act on diagnostics.

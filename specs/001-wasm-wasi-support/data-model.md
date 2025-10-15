# Data Model

## Entity: WasmFeatureMatrix
- **Description**: Canonical registry that tracks every WebAssembly instruction, section, and proposal flag along with its translation status inside Wasdon.
- **Fields**:
  - `feature_id` (string): Stable identifier, e.g., `i32.add`, `bulk_memory.memory_fill`.
  - `category` (enum: `numeric`, `memory`, `table`, `control`, `reference_types`, `simd`, `exception_handling`, `module`): Groups features for planning.
  - `status` (enum: `unsupported`, `planned`, `implemented`, `stubbed`): Drives gating logic and diagnostics.
  - `minimum_version` (string): First Wasdon release expected to ship support; `planned` rows must populate this.
  - `notes` (string, optional): Links to design docs, mitigations, or VRChat constraints.
- **Relationships**:
  - One-to-many with `InstructionLoweringPlan` (a plan references multiple features).
  - Aggregated by `CompatibilityReport` when formatting unsupported feature lists.
- **Validation Rules**:
  - Every new WebAssembly instruction introduced in specs MUST have a corresponding row before implementation merges.
  - `status=implemented` requires at least one regression test referencing the feature.
  - `minimum_version` required whenever `status` is not `unsupported`.
- **State Transitions**:
  - `unsupported` → `planned` when scoped in an approved spec.
  - `planned` → `implemented` after code, tests, docs, and benchmarks land.
  - `implemented` → `stubbed` only if reverting to diagnostics; must cite regression ticket.

## Entity: InstructionLoweringPlan
- **Description**: Design-time artifact representing how a cluster of WebAssembly instructions lower into Udon assembly primitives.
- **Fields**:
  - `plan_id` (string): e.g., `numeric-add-sub`, `control-br-block`.
  - `features` (list of `feature_id`): Linked features handled by the plan.
  - `udon_primitives` (list of strings): Required Unity/VRChat functions and opcodes.
  - `preconditions` (list of strings): Translator invariants (e.g., stack discipline, value type availability).
  - `postconditions` (list of strings): Guaranteed Udon state after lowering (e.g., stack height, exported labels).
  - `test_fixtures` (list of paths): `.wasm`, `.wat`, or fuzz seeds that must exist before implementation.
- **Relationships**:
  - Many-to-one with `WasmFeatureMatrix`.
  - References `WasiHostAdapter` for WASI-bound features.
- **Validation Rules**:
  - All `features` must exist in `WasmFeatureMatrix` with `status` ≠ `unsupported`.
  - `test_fixtures` cannot be empty; if tests are TBD, include a placeholder path and mark plan as `draft`.
- **State Transitions**:
  - `draft` (concept-only) → `ready` once fixtures and primitives identified.
  - `ready` → `enforced` when corresponding code merges and CI asserts pre/post conditions.

## Entity: WasiHostAdapter
- **Description**: Represents a concrete mapping between a WASI import and host-side behavior in VRChat/Unity.
- **Fields**:
  - `module` (string): WASI namespace, e.g., `wasi_snapshot_preview1`.
  - `function` (string): Specific function name (`fd_write`, `proc_exit`).
  - `support_level` (enum: `unsupported`, `diagnostic_only`, `minimal`, `full`): Communicates runtime behavior.
  - `udon_binding` (string): Fully qualified Udon/Unity function invoked (e.g., `UnityEngine.Debug.Log`).
  - `return_strategy` (enum: `ok`, `error_code`, `panic`): Emscripten-style return semantics to emulate.
  - `side_effects` (list of strings): Notes about logging, state mutation, or determinism caveats.
  - `tests` (list of paths): Fixtures asserting expected behavior.
- **Relationships**:
  - Associated with `InstructionLoweringPlan` entries for syscall dispatch.
  - Summarized in `CompatibilityReport.wasi_imports` to render implemented vs diagnostic status.
- **Validation Rules**:
  - `support_level=minimal` requires at least one integration test verifying behavior and deterministic output.
  - `udon_binding` must reference an approved API from the platform support matrix.
  - Unsupported functions must still appear with `support_level=diagnostic_only` to keep reporting exhaustive.
- **State Transitions**:
  - `unsupported` → `diagnostic_only` when detection exists.
  - `diagnostic_only` → `minimal` when host shim is implemented.
  - `minimal` → `full` if richer semantics (e.g., fd_read) later land.

## Entity: BenchmarkProfile
- **Description**: Records benchmark scenarios required by Constitution principle P3 for regression tracking.
- **Fields**:
  - `profile_id` (string): e.g., `baseline-linear-memory`, `wasi-fd-write`.
  - `workload` (string): Path to fixture or benchmark harness.
  - `metric` (enum: `wall_time`, `allocations`, `bytes_emitted`): Primary measurement tracked.
  - `threshold` (float): Acceptable regression percentage (default 10%).
  - `last_recorded` (datetime): Timestamp of most recent benchmark run.
  - `notes` (string, optional): Hardware assumptions or mitigation steps.
- **Relationships**:
  - Linked to `InstructionLoweringPlan` to ensure each major feature has a corresponding performance check.
  - Referenced by release checklist automation.
- **Validation Rules**:
  - `threshold` must be ≤10 unless an exception is approved and documented.
  - `last_recorded` must update before tagging a release containing relevant changes.
- **State Transitions**:
  - `planned` → `active` when benchmark script and fixture are committed.
  - `active` → `deprecated` once replaced by a newer profile (must cite successor).

## Entity: DiagnosticsPipeline
- **Description**: Enhanced diagnostics subsystem that surfaces unsupported features and WASI gaps with actionable messaging.
- **Fields**:
  - `trigger` (enum: `unsupported_feature`, `wasi_missing_shim`, `performance_warning`, `determinism_risk`).
  - `message` (string): User-facing detail referencing mitigation.
  - `severity` (enum: `info`, `warning`, `error`).
  - `linked_features` (list of `feature_id`): Features implicated in the diagnostic.
  - `run_id` (string): Associates message with a `TranslationRun`.
- **Relationships**:
  - Populated from `WasmFeatureMatrix` status and `WasiHostAdapter` support levels.
  - Summarized inside `CompatibilityReport`.
- **Validation Rules**:
  - Diagnostics must include mitigation when `severity=error`.
  - Multiple diagnostics referencing the same feature should coalesce unless they denote distinct issues.
- **State Transitions**:
  - `pending` (detected during parsing) → `finalized` when compatibility report renders.
  - `finalized` → `archived` when stored for analytics dashboards.

## State Transitions Summary
- `WasmFeatureMatrix` drives planning by advertising coverage status; `InstructionLoweringPlan` consumes these rows to coordinate implementation, generating fixtures and benchmarks (`BenchmarkProfile`) ahead of code.
- `WasiHostAdapter` captures host bindings; when set to `minimal`, diagnostics downgrade from errors to info, and corresponding tests verify deterministic behavior.
- `DiagnosticsPipeline` aggregates signals from matrix and host adapters to inform users and populate compatibility reports, maintaining the constitution’s documentation and UX guarantees.

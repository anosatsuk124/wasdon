# Tasks: Rust WASM to Udon Translator MVP

**Input**: Design documents from `/specs/001-rust-wasm-webassembly/`  
**Prerequisites**: plan.md (required), spec.md (required for user stories), research.md, data-model.md, contracts/  
**Tests**: Tests are REQUIRED when behavior changes. Include unit, integration, fuzz, and golden-output updates that demonstrate failing-first coverage per the constitution.  
**Organization**: Tasks are grouped by user story to enable independent implementation and testing of each story.

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Project initialization and basic structure

- [ ] T001 [Setup] Scaffold integration test harness in `tests/integration/mod.rs` so upcoming stories can register translator scenarios.
- [ ] T002 [Setup] Record pre-change release timing for `wasm/linear_memory.wat` in `docs/perf/baseline.md` using `/usr/bin/time -f "%E" cargo run --release --bin wasdon -- wasm/linear_memory.wat --output /tmp/linear_memory.uasm`.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Core infrastructure that MUST be complete before ANY user story can be implemented  
**CRITICAL WARNING**: No user story work can begin until this phase is complete.

- [ ] T003 [Found] Define `TranslationRun` lifecycle struct in `src/core/translation_run.rs` capturing `run_id`, `input_module`, `execution_mode`, `exit_code`, and `timing_ms`.
- [ ] T004 [Found] Register the new translation run module in `src/core/mod.rs` and expose it through `src/lib.rs` for CLI consumers.
- [ ] T005 [Found] Implement `CompatibilityReport` builder in `src/core/compatibility.rs` with fields for `status`, `unsupported_features`, `wasi_imports`, `warnings`, `imports_summary`, and `outputs`.
- [ ] T006 [Found] Initialize translation run scaffolding in `src/bin/translator/main.rs` to create a `TranslationRun`, populate basic metadata, and emit a placeholder compatibility summary.

**Checkpoint**: Foundation ready – user story implementation can now begin in parallel.

---

## Phase 3: User Story 1 – Translate core/alloc modules (Priority: P1)

**Goal**: Translate Rust `core`/`alloc` modules into deterministic Udon assembly artifacts matching committed goldens.  
**Independent Test**: `cargo run --bin wasdon -- wasm/core_alloc_minimal.wasm --output uasm/core_alloc_minimal.uasm` produces a deterministic file matching the golden reference.

### Tests for User Story 1 (write first; ensure they fail before implementation)

- [ ] T007 [P] [US1] Add `wasm/core_alloc_minimal.wat` and compiled `wasm/core_alloc_minimal.wasm` fixture covering the minimal core/alloc module.
- [ ] T008 [P] [US1] Commit baseline golden output `uasm/core_alloc_minimal.uasm` capturing expected `_stack` allocation and constructor sequences.
- [ ] T009 [P] [US1] Add failing integration test `tests/integration/translator_core_alloc.rs` asserting the translator output matches `uasm/core_alloc_minimal.uasm`.
- [ ] T010 [P] [US1] Extend `#[cfg(test)]` coverage in `src/core/wasm2uasm.rs` to exercise i32 load/store translation against in-memory fixtures.

### Implementation for User Story 1

- [ ] T011 [US1] Update `src/wasm/parser.rs` to surface linear memory sections and operator streams required for core/alloc translation.
- [ ] T012 [US1] Enhance `src/core/wasm2uasm.rs` to emit deterministic Udon units for memory operations that mirror `uasm/core_alloc_minimal.uasm`.
- [ ] T013 [US1] Extend `src/udon/uasm/data.rs` and `src/udon/uasm/codegen.rs` to allocate `_stack` data entries and generate constructor/set/get extern calls.
- [ ] T014 [US1] Implement a `--output` flag in `src/bin/translator/main.rs` to write `.uasm` files while preserving deterministic ordering.
- [ ] T015 [US1] Populate `TranslationRun.output_artifact` and enrich `CompatibilityReport` serialization so CLI runs emit data/code metadata.
- [ ] T016 [P] [US1] Update `specs/001-rust-wasm-webassembly/quickstart.md` with the `core_alloc_minimal` workflow and diff verification steps.

**Checkpoint**: User Story 1 complete – deterministic translation golden passes and CLI supports `--output`.

---

## Phase 4: User Story 2 – Receive actionable diagnostics (Priority: P2)

**Goal**: Surface actionable diagnostics when unsupported WebAssembly features are encountered, returning exit code `2`.  
**Independent Test**: Running the translator on `wasm/unsupported_bulk_memory.wasm` exits with status `2` and prints a structured diagnostic naming the unsupported instruction.

### Tests for User Story 2 (write first; ensure they fail before implementation)

- [ ] T017 [P] [US2] Add `wasm/unsupported_bulk_memory.wat` and compiled `wasm/unsupported_bulk_memory.wasm` exercising bulk-memory operators.
- [ ] T018 [P] [US2] Add failing integration test `tests/integration/translator_bulk_memory_failure.rs` asserting exit code `2` and diagnostic contents.
- [ ] T019 [P] [US2] Add unit coverage in `src/core/compatibility.rs` validating `unsupported_features` rendering and mitigation messaging.

### Implementation for User Story 2

- [ ] T020 [US2] Detect bulk-memory and other unsupported operators in `src/core/wasm2uasm.rs`, pushing structured diagnostics into the `CompatibilityReport`.
- [ ] T021 [US2] Update `src/bin/translator/main.rs` to map validation failures to exit code `2` and print diagnostics to stderr.
- [ ] T022 [US2] Extend `src/core/translation_run.rs` to distinguish `validation_failure` versus `internal_error` statuses and align exit codes.
- [ ] T023 [P] [US2] Document diagnostic catalog and mitigation guidance in `docs/diagnostics.md`.

**Checkpoint**: User Story 2 complete – unsupported features emit actionable diagnostics with exit code `2`.

---

## Phase 5: User Story 3 – Plan for WASI expansion (Priority: P3)

**Goal**: Detect WASI imports during translation and provide a compatibility report that guides future support decisions.  
**Independent Test**: Translating `wasm/wasi_preview1_stub.wasm` generates a compatibility report listing WASI imports and exits without emitting invalid Udon assembly.

### Tests for User Story 3 (write first; ensure they fail before implementation)

- [ ] T024 [P] [US3] Add `wasm/wasi_preview1_stub.wat` and compiled `wasm/wasi_preview1_stub.wasm` highlighting WASI imports.
- [ ] T025 [P] [US3] Add integration test `tests/integration/translator_wasi_report.rs` asserting the compatibility report lists detected WASI imports.
- [ ] T026 [P] [US3] Extend unit tests in `src/core/compatibility.rs` to cover WASI import detection and reporting.

### Implementation for User Story 3

- [ ] T027 [US3] Update `src/wasm/parser.rs` to expose import module/function metadata necessary for WASI detection.
- [ ] T028 [US3] Implement WASI detection logic in `src/core/compatibility.rs` and ensure the CLI prints the compatibility summary for every run.
- [ ] T029 [P] [US3] Create `docs/wasi-roadmap.md` summarizing detected imports and outlining follow-up actions for future WASI support.

**Checkpoint**: User Story 3 complete – compatibility reports flag WASI dependencies and exit gracefully.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Improvements that affect multiple user stories

- [ ] T030 [Polish] Refresh `docs/perf/baseline.md` with post-change timings for `linear_memory.wat` and `core_alloc_minimal.wasm`, confirming ≤10% regression.
- [ ] T031 [Polish] Validate `specs/001-rust-wasm-webassembly/quickstart.md` commands end-to-end and capture results in `docs/runbook/verification.md`.
- [ ] T032 [Polish] Document final `cargo fmt`, `cargo clippy`, and `cargo test --workspace --all-features` validation in `docs/release-checklist.md`.

---

## Dependencies & Execution Order

- Phase 1 (Setup) must complete before Phase 2 begins.  
- Phase 2 (Foundational) blocks all user stories; complete T003–T006 before starting any US tasks.  
- User Story phases proceed in priority order (US1 → US2 → US3) but may run in parallel once their prerequisites are satisfied.  
- Phase 6 (Polish) depends on completion of all targeted user stories.

## Parallel Execution Examples

- **User Story 1 (US1)**: T007, T008, and T009 can run in parallel to build fixtures and tests before T011–T015.  
- **User Story 2 (US2)**: T017, T018, and T019 proceed concurrently while implementation tasks T020–T022 follow sequentially.  
- **User Story 3 (US3)**: T024, T025, and T026 execute in parallel to prep tests before T027–T028.  
- **Cross-Story**: Documentation tasks T016, T023, and T029 are parallelizable once their associated implementation changes stabilize.

## Implementation Strategy

1. Deliver the MVP by finishing Phases 1–3, validating deterministic translation for `core_alloc_minimal`.  
2. Layer diagnostics from Phase 4 to keep failures actionable without regressing the MVP.  
3. Add WASI detection in Phase 5 to future-proof the translator while maintaining independent testability.  
4. Close with Phase 6 polish tasks, re-running performance measurements and repository-wide quality gates before release.


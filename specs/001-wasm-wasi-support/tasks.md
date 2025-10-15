# Tasks: WASM spec completion and minimal WASI support

**Input**: Design documents from `/specs/001-wasm-wasi-support/`
**Prerequisites**: plan.md (available), spec.md (missing — foundational task will create it), research.md, data-model.md, contracts/

**Tests**: The constitution requires failing coverage before behavior changes. Each story includes tasks to add fixtures or tests that enforce the new functionality.

**Organization**: Tasks are grouped by user story (US1–US3) so each increment can ship independently. Setup and Foundational phases unblock story work, followed by a final polish pass.

*Note*: Because `specs/001-wasm-wasi-support/spec.md` is missing, a foundational task creates the prioritized user stories before implementation begins.

## Format: `[ID] [P?] [Story] Description`
- **[P]**: Can run in parallel (different files, no direct dependency)
- **[Story]**: Label for the user story or phase (e.g., `US1`, `Setup`, `Foundational`)
- Include exact file paths in descriptions

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Establish environment health and performance baselines.

- [X] T001 [Setup] Run `cargo build --workspace --features std` to confirm workspace readiness (`/home/anosatsuk124/Work/wasdon`)
- [X] T002 [Setup] Capture baseline translation timing with `/usr/bin/time -f "%E" cargo run --release --bin wasdon -- wasm/linear_memory.wat --output /tmp/linear_memory.uasm` and record results in `docs/perf/wasm-wasi-support-baseline.md`
- [X] T003 [Setup] Execute `cargo fmt --all` and `cargo clippy --workspace --all-targets --all-features`, documenting outcomes in a new “Baseline toolchain status” subsection inside `specs/001-wasm-wasi-support/research.md`

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Create governance artifacts required before story implementation.

- [X] T004 [Foundational] Author `specs/001-wasm-wasi-support/spec.md` defining prioritized user stories (P1–P3), acceptance criteria, and performance/UX requirements
- [X] T005 [Foundational] Draft `docs/feature-matrix/coverage-roadmap.md` enumerating missing WebAssembly instruction groups and mapping them to planned WasmFeatureMatrix entries

**Checkpoint**: Foundation ready — user story implementation can now begin.

---

## Phase 3: User Story 1 – Coverage Governance & Feature Matrix (Priority: P1)

**Goal**: Provide a canonical Wasm feature matrix and CLI tooling (`--emit-feature-matrix`) so maintainers can track coverage expansion.

**Independent Test**: `cargo run --bin wasdon -- --emit-feature-matrix target/feature-matrix.json` generates a JSON file listing all features with accurate statuses and benchmark metadata.

### Implementation Tasks

- [X] T006 [US1] Implement `WasmFeatureMatrix`, `FeatureMatrixEntry`, `InstructionLoweringPlan`, and `BenchmarkProfile` structs in `src/core/feature_matrix/mod.rs` following `specs/001-wasm-wasi-support/data-model.md`
- [X] T007 [US1] Add serialization helpers in `src/core/feature_matrix/io.rs` to persist the matrix and benchmark profiles as JSON
- [X] T008 [US1] Wire `src/bin/translator/main.rs` to parse `--emit-feature-matrix` and write the matrix payload to the requested path
- [X] T009 [P] [US1] Document matrix usage in `specs/001-wasm-wasi-support/quickstart.md` and create `docs/feature-matrix/README.md` describing governance workflow
- [X] T010 [P] [US1] Add unit coverage in `tests/unit/feature_matrix.rs` verifying serialization/deserialization round-trips and required fields

**Checkpoint**: Exportable feature matrix available; governance workflow documented.

---

## Phase 4: User Story 2 – Core WASM Instruction Support (Priority: P1)

**Goal**: Translate core numeric and control-flow operators, driven by the feature matrix and selectable via `--feature-profile`.

**Independent Test**: `cargo run --release --bin wasdon -- --feature-profile numeric wasm/core_numeric_suite.wasm --output uasm/core_numeric_suite.uasm` emits output matching the committed golden file.

### Implementation Tasks

- [ ] T011 [US2] Add fixtures `wasm/core_numeric_suite.wasm` and `uasm/core_numeric_suite.uasm`, updating `specs/001-wasm-wasi-support/plan.md` to reference the new golden pair
- [ ] T012 [US2] Extend `src/core/feature_matrix/mod.rs` to register numeric and control-flow features with implemented status and tie them to the `numeric` feature profile
- [X] T013 [US2] Implement numeric/control operator lowering in `src/core/wasm2uasm.rs` and extend `src/udon/uasm/data.rs` for required Udon opcodes (JUMP, JUMP_IF_FALSE, JUMP_INDIRECT implemented, along with control flow operators: block, loop, if, br, br_if, br_table, and numeric operators: i32.add, i32.lt_s, i32.ge_s, local.set)
- [ ] T014 [US2] Update `src/wasm/parser.rs` to recognize and forward the new operator set safely to the translation state
- [ ] T015 [P] [US2] Add integration coverage in `tests/integration/numeric_control.rs`, asserting the golden output matches expectations
- [ ] T016 [P] [US2] Update `docs/index.md` and append a "Numeric profile quickstart" section to `docs/feature-matrix/README.md`

**Checkpoint**: Numeric/control profile fully supported with deterministic golden output.

---

## Phase 5: User Story 3 – Minimal WASI Support (Priority: P2)

**Goal**: Provide minimal WASI support (fd_write, proc_exit) selectable via `--wasi-policy minimal`, while keeping other imports diagnostic-only.

**Independent Test**: `cargo run --release --bin wasdon -- --wasi-policy minimal wasm/wasi_fd_write_stub.wasm --output uasm/wasi_fd_write_stub.uasm` emits the golden file and the compatibility report flags the handled imports as `supportLevel: "minimal"`.

### Implementation Tasks

- [X] T017 [US3] Add fixtures `wasm/wasi_fd_write_stub.wasm` and `uasm/wasi_fd_write_stub.uasm`, noting them in `specs/001-wasm-wasi-support/plan.md`
- [X] T018 [US3] Introduce `src/core/wasi/mod.rs` (and submodules as needed) implementing `WasiHostAdapter` with minimal fd_write/proc_exit support per `data-model.md`
- [X] T019 [US3] Integrate the adapter with translation flow in `src/core/wasm2uasm.rs`, converting WASI imports into host calls and updating `CompatibilityReport` behavior
- [X] T020 [US3] Extend `src/bin/translator/main.rs` to parse `--wasi-policy` and thread the policy into translation state
- [X] T021 [P] [US3] Refresh `docs/wasi-roadmap.md` and add a WASI walkthrough to `specs/001-wasm-wasi-support/quickstart.md`
- [X] T022 [P] [US3] Add integration coverage in `tests/wasi_minimal.rs` asserting adapter behavior and compatibility report output

**Checkpoint**: Minimal WASI shims operational with updated documentation.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Align documentation, diagnostics, and quality gates across stories.

- [ ] T023 [Polish] Update `docs/diagnostics.md` with combined feature matrix/WASI guidance and record post-implementation benchmarks in `docs/perf/wasm-wasi-support-baseline.md`
- [ ] T024 [P] [Polish] Run final `cargo fmt`/`cargo clippy` and update the Constitution Check section in `specs/001-wasm-wasi-support/plan.md` to reflect completed gates

---

## Dependencies & Execution Order

- **Setup → Foundational → User Stories → Polish** (strict order; each phase requires the previous one complete).
- **User Story dependencies**:
  - US1 depends on Foundational (spec + roadmap) and unlocks governance tooling.
  - US2 depends on US1 structures (feature matrix/types) but delivers independently testable numeric support.
  - US3 depends on US1 (matrix scaffolding) and US2 fixtures only for shared CLI plumbing; WASI behavior remains independently verifiable.
- **Polish tasks** require all targeted user stories to finish.

---

## Parallel Execution Examples

### User Story 1
After T006–T008 finish, run documentation (T009) and unit coverage (T010) in parallel because they touch different files (`docs/**` vs `tests/**`).

### User Story 2
Once translation logic (T013–T014) lands, execute integration coverage (T015) and documentation updates (T016) concurrently to shorten cycle time.

### User Story 3
With adapter wiring (T018–T020) complete, documentation refresh (T021) and integration tests (T022) can proceed in parallel.

---

## Implementation Strategy

1. **MVP (US1 only)**: Complete Setup + Foundational → US1. Validate the feature matrix export before proceeding.
2. **Increment 2 (US2)**: Layer numeric/control support using the matrix profiles; ship once golden outputs pass.
3. **Increment 3 (US3)**: Deliver minimal WASI shims and updated quickstart guidance.
4. **Polish**: Harmonize docs/benchmarks and close out constitution gates.

This approach keeps each story independently deliverable while honoring governance and performance requirements.

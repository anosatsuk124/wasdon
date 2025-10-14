# Feature Specification: Rust WASM to Udon Translator MVP

**Feature Branch**: `001-rust-wasm-webassembly`  
**Created**: 2025-10-14  
**Status**: Draft  
**Input**: User description: "RustでWASM(WebAssembly)からUasm(Udon Assembly on VRChat)に変換するプログラムを書きたい。プRustのcore/allocで出力されるwasmに加えて、将来的にはWASIをサポートしたい。"

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Translate core/alloc modules (Priority: P1)

Rust developers compiling VRChat-friendly logic with `core`/`alloc` only dependencies want to convert the generated WebAssembly into Udon assembly so they can deploy it to their worlds.

**Why this priority**: This flow delivers immediate value by making existing Rust toolchains usable for VRChat content without manual translation.

**Independent Test**: `cargo run --bin wasdon -- wasm/core_alloc_minimal.wasm --output uasm/core_alloc_minimal.uasm` produces a deterministic file matching the golden reference.

**Acceptance Scenarios**:

1. **Given** the `wasm/core_alloc_minimal.wasm` fixture compiled from a `core/alloc` template, **When** the translator runs with default settings, **Then** the emitted `.uasm` matches the canonical artifact in `uasm/core_alloc_minimal.uasm`.
2. **Given** any supported fixture, **When** the translator is executed twice in succession, **Then** the two `.uasm` outputs are byte-identical, proving deterministic translation.

---

### User Story 2 - Receive actionable diagnostics (Priority: P2)

Rust developers experimenting beyond the supported subset need clear guidance when their module cannot be translated so they can adjust code or await future support.

**Why this priority**: Actionable diagnostics prevent wasted iteration cycles and clarify the boundaries of early support.

**Independent Test**: Running the translator on `wasm/unsupported_bulk_memory.wasm` exits with a non-zero status and prints a structured diagnostic that names the unsupported instruction.

**Acceptance Scenarios**:

1. **Given** a module using bulk-memory operations outside the supported set, **When** the translator runs, **Then** it exits with a non-zero status and the diagnostic names the failing instruction and suggested mitigation.
2. **Given** a missing input file path, **When** the translator runs, **Then** it surfaces an error explaining the file resolution issue without producing partial output.

---

### User Story 3 - Plan for WASI expansion (Priority: P3)

Technical leads planning future WASI support want immediate signaling when a module depends on WASI imports, along with a compatibility report that can guide roadmap prioritization.

**Why this priority**: Early detection of WASI gaps helps sequence future work and prevents silent failures for modules produced with WASI profiles.

**Independent Test**: Executing the translator on `wasm/wasi_preview1_stub.wasm` generates a compatibility report flagging WASI dependencies and the run exits gracefully without emitting invalid Udon assembly.

**Acceptance Scenarios**:

1. **Given** a module that imports WASI functions, **When** the translator runs, **Then** the run summary lists each WASI import and clearly states that translation is deferred pending future support.
2. **Given** a module without WASI imports, **When** the translator runs, **Then** the compatibility report states that the module is free of WASI dependencies.

---

### Edge Cases

- Input modules declaring multiple memories must be rejected with a diagnostic that explains the unsupported configuration.
- Large linear memory initializers (≥1 MiB) must either translate successfully within acceptable time or emit a performance warning alongside the result.
- CLI executions with malformed flags or missing output directories must fail fast with usage guidance and no partial files created.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The translator MUST accept `.wasm` or `.wat` inputs compiled from Rust `core`/`alloc` targets and emit `.uasm` output to stdout or a user-specified file.
- **FR-002**: Translation runs MUST produce deterministic `.uasm` output for identical inputs, verified by golden fixtures under `uasm/`.
- **FR-003**: The CLI MUST provide explicit exit codes: `0` for success, `2` for validation failures (unsupported features, missing files), and `1` for unexpected internal errors.
- **FR-004**: Unsupported WebAssembly features (including WASI imports and bulk-memory operations) MUST trigger structured diagnostics that identify the feature and recommend next steps.
- **FR-005**: Translation success MUST be covered by automated regression tests referencing shared fixtures (e.g., `wasm/core_alloc_minimal.wasm`) and asserting on the produced `.uasm`.
- **FR-006**: Each run MUST emit a compatibility summary documenting detected imports, exported functions mapped to Udon entry points, and any warnings deferred to future releases.

### Key Entities

- **WebAssembly Module**: Input artifact produced by Rust builds; characterized by imports, exports, memories, tables, and data segments that influence translation.
- **Udon Assembly Artifact**: Output text representing VRChat-compatible instructions; includes metadata about entry points and resource usage.
- **Compatibility Report**: Structured summary accompanying each run, capturing translation status, diagnostics, detected WASI dependencies, and warnings.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% of curated `core`/`alloc` fixtures translate to `.uasm` that matches committed golden files.
- **SC-002**: Translating the `wasm/core_alloc_minimal.wasm` fixture completes in under 3 seconds on a reference developer laptop (8-core CPU, SSD).
- **SC-003**: At least 90% of failed translations emit diagnostics that name the unsupported WebAssembly feature and give a next-step recommendation.
- **SC-004**: Every translation run produces a compatibility report that explicitly flags presence or absence of WASI imports, enabling roadmap tracking.

## Assumptions

- Initial scope targets Rust projects constrained to `core`/`alloc`; support for `std` or WASI-linked crates remains out of scope for this milestone.
- Users invoke the translator via the existing `wasdon` CLI on desktop environments with file system access.
- Reference fixtures (`wasm/core_alloc_minimal.wasm`, `wasm/unsupported_bulk_memory.wasm`, `wasm/wasi_preview1_stub.wasm`) will be added to the repository alongside corresponding golden outputs.
- Reference performance measurements assume an 8-core developer machine with SSD storage and no concurrent heavy workloads.

## Dependencies & Risks

- Upstream changes to VRChat's Udon assembly specification may require adjustments to translation rules and golden outputs.
- Accurate WASI detection depends on maintaining an up-to-date catalog of WASI import module names and functions.
- Deterministic output requires consistent ordering of functions and data segments; any nondeterminism in the parser or emitter modules will block release.

# Implementation Plan: Rust WASM to Udon Translator MVP

**Branch**: `001-rust-wasm-webassembly` | **Date**: 2025-10-14 | **Spec**: [/home/anosatsuk124/Work/wasdon/specs/001-rust-wasm-webassembly/spec.md]
**Input**: Feature specification from `/specs/001-rust-wasm-webassembly/spec.md`

## Summary

Deliver deterministic translation of the `wasm/linear_memory.wat` and `wasm/linear_memory.wasm` fixtures into the committed `uasm/linear_memory.uasm`, extending the existing parser/emitter so the CLI can compile Rust `core`/`alloc` modules with linear memory usage while emitting actionable diagnostics for unsupported features.

## Technical Context

**Language/Version**: Rust 1.75+ (Edition 2021) with `wasmparser-nostd` 0.100.1 already in use  
**Primary Dependencies**: `src/bin/translator/main.rs`, `src/wasm/parser.rs`, `src/core/wasm2uasm.rs`, `src/udon/uasm/*`, external crate `wasmparser` for decoding WASM payloads  
**Storage**: No persistent storage; translator operates on in-memory WASM buffers and emits text files  
**Testing**: `cargo test --workspace --all-features`; new golden comparison covering `wasm/linear_memory.{wat,wasm}` to `uasm/linear_memory.uasm`; integration harness under `tests/`  
**Target Platform**: `wasdon` CLI invoked from desktop shell, reading local fixtures and writing `.uasm` files  
**Project Type**: Rust workspace with translator crate plus proc-macro support crate (no service components)  
**Performance Goals**: Maintain ≤10% wall-clock delta when translating `wasm/linear_memory.wat`; capture baseline via `/usr/bin/time -f "%E" cargo run --release --bin wasdon -- wasm/linear_memory.wat --output /tmp/linear_memory.uasm` before and after changes  
**Constraints**: Preserve deterministic `.uasm` output ordering, keep CLI exit codes stable, respect VRChat Udon instruction limits, avoid regressions in global-section handling  
**Scale/Scope**: Touch translation pipeline (`src/core/wasm2uasm.rs` for operators/functions, `src/udon/uasm` for code emission), CLI glue, and add new integration tests plus fixture documentation  
**Integration Notes**: Mirror the committed `uasm/linear_memory.uasm` sequence by allocating `_stack` data entries and emitting constructor/set/get/log extern calls corresponding to WASM memory operations

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- [x] **P1 Code Quality Safeguards**: Changes confined to idiomatic Rust modules (`src/core/wasm2uasm.rs`, `src/bin/translator/main.rs`, `src/udon/uasm/*`); plan enforces `cargo fmt --all` and `cargo clippy --workspace --all-targets --all-features` prior to submission, with inline comments only where translation rules need clarification.
- [x] **P2 Test-Driven Verification**: Introduce integration test comparing generated `.uasm` against `uasm/linear_memory.uasm`, add unit coverage for operator interpretation, and ensure failure cases for unsupported features are asserted (missing fixture triggers exit code `2`).
- [x] **P3 Experience & Performance Integrity**: CLI retains argument contract while adding optional `--output`; document usage in `README.md` and measure translation time for `wasm/linear_memory.wat`, recording baseline before changes to verify ≤10% regression.

*Post-design review*: No additional risks identified; all gates remain satisfied with deliverables captured in `research.md`, `data-model.md`, and the OpenAPI contract.

## Project Structure

### Documentation (this feature)

```
specs/001-rust-wasm-webassembly/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
└── tasks.md               # generated later via /speckit.tasks
```

### Source Code (repository root)

```
src/
├── bin/
│   └── translator/
│       └── main.rs
├── core/
│   ├── mod.rs
│   ├── mangle.rs
│   └── wasm2uasm.rs
├── wasm/
│   ├── mod.rs
│   └── parser.rs
└── udon/
    ├── mod.rs
    └── uasm/
        ├── codegen.rs
        ├── data.rs
        └── mod.rs

uasm/
└── linear_memory.uasm      # golden artifact

wasm/
├── linear_memory.wasm
├── linear_memory.wat
└── no_std.wat

tests/
└── integration/
    └── translator_linear_memory.rs (planned)
```

**Structure Decision**: Single translator workspace; additions remain within existing module hierarchy (parser → core interpreter → Udon emitter) with tests under `tests/integration`.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|

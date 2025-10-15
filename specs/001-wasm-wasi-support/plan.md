# Implementation Plan: WASM spec completion and minimal WASI support

**Branch**: `001-wasm-wasi-support` | **Date**: 2025-10-14 | **Spec**: NEEDS_CLARIFICATION (`/specs/001-wasm-wasi-support/spec.md` missing)
**Input**: Feature specification from `/specs/001-wasm-wasi-support/spec.md` (file absent; confirm scope with stakeholders)

## Summary

The user request calls for implementing all currently unhandled portions of the WASM specification within the Wasdon translator and adding minimal WASI support. Repository review confirms there is no formal feature spec, and the translator presently only covers bespoke helper functions tied to linear memory examples. Immediate next step is to author a detailed specification that enumerates required instruction groups and acceptance criteria before expanding support, while scoping “minimal WASI” to concrete functions (fd_write, proc_exit) per the WASI roadmap.

## Technical Context

**Language/Version**: Rust 1.75 (Edition 2021) baseline maintained by workspace  
**Primary Dependencies**: `src/core` translation primitives, `src/wasm` parsers, `src/udon/uasm` emitters, CLI entry `src/bin/translator/main.rs`, plus `crates/parser-implementer-macro` if macro support is needed for new instruction patterns  
**Storage**: Remains stateless; minimal WASI subset routes stdout/stderr through Unity logging without persistent filesystem usage  
**Testing**: Extend `cargo test --workspace --all-features`, add new fixtures + golden `.uasm` outputs for each instruction group and WASI shim, and seed fuzz corpus with new modules prior to implementation  
**Target Platform**: CLI translator generating Udon-compatible assembly for VRChat; WASI scope limited to `wasi_snapshot_preview1::fd_write` and `proc_exit` initial support, other functions remain diagnostics until future phases  
**Project Type**: Single Rust workspace with translator crate and supporting proc-macro crate  
**Performance Goals**: Maintain ≤10% regression relative to current translation time for `wasm/linear_memory.wat` using `/usr/bin/time -f "%E" cargo run --release --bin wasdon -- wasm/linear_memory.wat --output /tmp/linear_memory.uasm`, and add analogous measurements once WASI fixtures exist  
**Constraints**: Preserve deterministic `.uasm` output, respect VRChat UdonVM limits (stack, memory, syscalls), ensure formatter/linter cleanliness, document any CLI UX changes, and phase instruction support to avoid destabilizing current MVP  
**Scale/Scope**: Translator currently supports only linear-memory helper paths (`store_value`, `load_value`); full WASM + WASI coverage will require staged milestones across `src/wasm`, `src/core`, `src/udon`, CLI, fixtures, docs, and proc-macro crate.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- [ ] **P1 Code Quality Safeguards**: Blocked pending authored spec and instruction gap catalog; translator currently errors on most operators (`src/core/wasm2uasm.rs`) so staged refactors plus fmt/clippy plans must be documented before coding.
- [ ] **P2 Test-Driven Verification**: Requires definition of new fixtures (arithmetic, control flow, fd_write/proc_exit) with golden `.uasm`, associated unit/integration tests, and fuzz seeds to fail before implementation proceeds.
- [ ] **P3 Experience & Performance Integrity**: Must outline CLI UX implications (e.g., WASI mode flags or diagnostics), update docs/quickstart, and record benchmark procedure for `linear_memory` plus new WASI workloads; no approval yet because spec is missing.

**Post-Design Evaluation**: All constitution gates remain in ERROR status because a formal feature specification is absent and no pre-implementation test suite has been authored yet. Work cannot advance to coding until these artifacts exist and checks flip to ✅.

## Project Structure

### Documentation (this feature)

```
specs/001-wasm-wasi-support/
├── plan.md
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/           # Phase 1 output
└── tasks.md             # Phase 2 output (via /speckit.tasks)
```

### Source Code (repository root)

```
src/
├── bin/
│   └── translator/
│       └── main.rs
├── core/
├── wasm/
├── udon/
└── lib.rs

crates/
└── parser-implementer-macro/

fuzz/
├── corpus/
│   └── translating_wasm2udon_validation/
└── targets/

wasm/
uasm/
docs/
```

**Structure Decision**: Feature work spans the existing translator crate (`src/{core,wasm,udon}`), CLI (`src/bin/translator/main.rs`), shared proc macros, and documentation/test artifacts across `wasm/`, `uasm/`, and `fuzz/`. No new top-level projects are introduced.

## Test Fixtures

- `wasm/core_numeric_suite.wat` + `wasm/core_numeric_suite.wasm`: numeric/control regression module exercising `i32.const`, `global.get`, `i32.store` (with offsets), `i32.load`, and `return`.
- `uasm/core_numeric_suite.uasm`: deterministic golden output for the numeric profile command used in Phase 4.

## Complexity Tracking

*Fill ONLY if Constitution Check has violations that must be justified*

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|--------------------------------------|

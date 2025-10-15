# Coverage Roadmap: WASM & Minimal WASI

This roadmap captures the initial inventory for `WasmFeatureMatrix` entries. It enumerates
the WebAssembly instruction groups that must transition from `unsupported` to
`implemented` across the upcoming user stories and ties each cluster to the appropriate
milestone.

## Legend

- **Status**: Current expectation for the matrix (`unsupported`, `planned`, `implemented`,
  `stubbed`).
- **Milestone**: Target story/phase responsible for the transition.
- **Fixtures**: Required artifacts that must exist (and fail) before implementation.

## Baseline Inventory

| Category | Feature IDs (examples) | Status | Milestone | Notes / Fixtures |
|----------|-----------------------|--------|-----------|------------------|
| Module setup | `module.memory`, `module.global.mutable`, `module.export.func` | planned | Foundational → US2 | Parser recognises sections, but translation lacks matrix tracking. Fixtures: `wasm/linear_memory.wasm` |
| Numeric constants | `i32.const`, `i64.const`, `f32.const`, `f64.const` | planned | US2 (numeric profile) | Only `i32.const` used in baseline fixture; others remain `unsupported` pending additional tests |
| Numeric arithmetic | `i32.add`, `i32.sub`, `i32.mul`, `f32.add`, … | unsupported | Post-US2 follow-up | Not needed for `linear_memory`, defer until broader suite defined |
| Memory access | `i32.load`, `i32.load offset`, `i32.store`, `i32.store offset` | planned | US2 | Current translator contains stubs; golden output required (`uasm/core_numeric_suite.uasm`) |
| Globals | `global.get`, `global.set` | planned | US2 | Mutating globals currently stubbed out; needs registration in matrix |
| Control flow | `return`, `end`, `block`, `loop` | planned | US2 | `return` is hard-stop failure today; `block`/`loop` remain `unsupported` until control fixtures exist |
| Imports (WASI minimal) | `wasi_snapshot_preview1.fd_write`, `wasi_snapshot_preview1.proc_exit` | planned | US3 | Requires adapter module + `uasm/wasi_fd_write_stub.uasm` golden |
| Imports (WASI diagnostics) | Remaining `wasi_snapshot_preview1::*` | unsupported → stubbed | US3 | Emit diagnostics with mitigation messaging; no host binding |
| Diagnostics | `compatibility.report`, `feature.matrix` serialization | planned | US1 | Required for governance export and CLI flags |

## Execution Phases

1. **Foundational**: land this roadmap + spec so matrices have scoped entries.
2. **US1 (Governance)**: implement matrix data structures and export pipeline; all rows
   remain `planned`/`unsupported` but become visible.
3. **US2 (Numeric & Control)**: transition the rows needed by `linear_memory` to
   `implemented`, commit fixtures/goldens, and ensure the CLI profile passes.
4. **US3 (Minimal WASI)**: mark `fd_write`/`proc_exit` as `minimal` via adapters and set
   other WASI imports to `diagnostic_only`.

## Next Steps

- Extend roadmap once additional instruction suites (e.g., table ops, bulk memory) enter
  scope.
- Add benchmarking profiles corresponding to each implemented cluster to satisfy
  constitution requirement P3.

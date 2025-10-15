# Feature Matrix Governance

The feature matrix is the canonical summary of Wasdon's WebAssembly coverage. It is
generated via:

```bash
cargo run --bin wasdon -- --emit-feature-matrix target/feature-matrix.json
```

The flag does not require an input module; when supplied alongside one, translation still
occurs after the matrix is emitted.

## Workflow

1. **Generate** a fresh matrix before and after large translator changes. The JSON file
   should be committed to track status transitions.
2. **Edit** entries by updating the source (`src/core/feature_matrix/mod.rs`). Each entry
   must declare:
   - Stable `feature_id` (e.g., `i32.const`, `module.memory`).
   - `status` and `minimum_version` for any state other than `unsupported`.
3. **Enforce** validation through `WasmFeatureMatrix::validate()`. Features marked
   `implemented` require a lowering plan that lists the feature and at least one committed
   test fixture.
4. **Benchmark** thresholds via `BenchmarkProfile` entries. Records map directly to
   commands captured under `docs/perf/`.

## JSON Schema Overview

```json
{
  "entries": [
    {
      "feature_id": "i32.const",
      "category": "numeric",
      "status": "planned",
      "minimum_version": "0.2.0",
      "notes": "Baseline numeric operators for linear memory demo"
    }
  ],
  "lowering_plans": [
    {
      "plan_id": "linear-memory-baseline",
      "features": ["i32.const", "i32.store", "i32.load"],
      "udon_primitives": ["Push", "Extern", "Copy"],
      "preconditions": [],
      "postconditions": ["Translator maintains stack pointer invariants for globals"],
      "test_fixtures": ["wasm/linear_memory.wasm"]
    }
  ],
  "benchmarks": [
    {
      "profile_id": "baseline-linear-memory",
      "workload": "cargo run --release --bin wasdon -- wasm/linear_memory.wasm --output /tmp/linear_memory.uasm",
      "metric": "wall_time",
      "threshold": 10.0,
      "notes": "Baselines recorded in docs/perf/wasm-wasi-support-baseline.md"
    }
  ]
}
```

## Updating Status

- Move a feature to `planned` when scope is approved and a minimum version is decided.
- Promote to `implemented` only when code, tests, docs, and benchmarks land in the same
  change set.
- Downgrade to `stubbed` if functionality regresses but diagnostics are still surfaced.

Run `cargo test --workspace --all-features` to exercise the serialization round-trip
coverage in `tests/unit/feature_matrix.rs`.

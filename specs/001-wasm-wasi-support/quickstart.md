# Quickstart: Planning Full WASM + Minimal WASI Support

1. **Synchronize workspace dependencies**
   ```bash
   cargo build --workspace --features std
   ```
   Building with `std` enables structured logging while validating fmt/clippy readiness.

2. **Capture baseline translation performance**
   ```bash
   /usr/bin/time -f "%E" cargo run --release --bin wasdon -- wasm/linear_memory.wat --output /tmp/linear_memory.uasm
   ```
   Record the elapsed time; all feature work must remain within the constitution’s ±10 % regression guardrail.

3. **Generate feature matrix draft**
   ```bash
   cargo run --bin wasdon -- --emit-feature-matrix target/feature-matrix.json
   ```
   The new planning flag serializes the `WasmFeatureMatrix` without requiring an input module. Commit the JSON snapshot and follow the workflow in `docs/feature-matrix/README.md` when updating feature statuses.

4. **Translate a module with minimal WASI policy**
   ```bash
   cargo run --release --bin wasdon -- \
     --wasi-policy minimal \
     --feature-profile numeric \
     wasm/wasi_fd_write_stub.wasm \
     --output target/wasi_fd_write_stub.uasm
   ```
   Expected behavior: fd_write maps to Unity logging, proc_exit terminates gracefully, and unsupported imports remain diagnostics.

5. **Run expanded regression suite**
   ```bash
   cargo test --workspace --all-features
   cargo fuzz run translating_wasm2udon_validation -- -only_ascii=1
   ```
   Ensure new instruction fixtures and WASI adapters are covered by unit, integration, and fuzz tests.

6. **Inspect compatibility report**
   ```bash
   cargo run --release --bin wasdon -- \
     --emit-report target/reports/wasi_fd_write_stub.json \
     wasm/wasi_fd_write_stub.wasm
   cat target/reports/wasi_fd_write_stub.json | jq '.wasiImports'
   ```
   Verify WASI imports now report `supportLevel: "minimal"` instead of `diagnostic_only`.

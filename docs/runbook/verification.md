# Quickstart Verification – 2025-10-14

**Commit**: 9321f04  
**System**: Linux 6.6.87.2-microsoft-standard-WSL2  
**Rust**: rustc 1.89.0 (29483883e 2025-08-04)

## Command Log

| Step | Command | Outcome | Notes |
|------|---------|---------|-------|
| 1 | `cargo build --workspace` | ✅ Success | Build completed with existing warnings for unused imports/variables in `src/core/mangle.rs`, `src/udon/uasm/codegen.rs`, and fuzz harness; no errors. |
| 2 | `cargo run --release --bin wasdon -- wasm/core_alloc_minimal.wasm --output target/core_alloc_minimal.uasm` | ✅ Success | Generated deterministic Udon artifact in `target/core_alloc_minimal.uasm`; CLI emitted standard warnings only. |
| 3 | `diff -u uasm/core_alloc_minimal.uasm target/core_alloc_minimal.uasm` | ✅ Clean | No differences detected between translated output and golden file. |
| 4 | `cargo test --workspace --all-features` | ✅ 0 failures | All workspace unit, integration, and fuzz harness tests passed; repeated lint warnings (unused imports/variables) surfaced but did not fail the run. |
| 5 | `TIMEFORMAT='%3R' cargo run --release --bin wasdon -- wasm/core_alloc_minimal.wasm --output /tmp/core_alloc_quickstart.uasm` | ✅ 0.071 s | Warm-cache performance sample for documentation; runtime reported as 0 ms in compatibility report, wall-clock dominated by CLI startup. |
| 6 | `diff -u uasm/core_alloc_minimal.uasm /tmp/core_alloc_quickstart.uasm` | ✅ Clean | Confirms quickstart-generated artifact remains byte-identical to the committed golden. |

## Artifacts & Observations

- `target/core_alloc_minimal.uasm` and `/tmp/core_alloc_quickstart.uasm` both match `uasm/core_alloc_minimal.uasm`.
- Repeated compiler warnings (unused imports/variables, dead code) remain outstanding but unchanged from prior runs; they are tracked separately from this verification.
- Performance measurement uses Bash `TIMEFORMAT` because `/usr/bin/time` is absent in the current environment.

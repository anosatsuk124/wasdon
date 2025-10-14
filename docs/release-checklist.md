# Release Checklist – 2025-10-14

| Check | Command | Result | Notes |
|-------|---------|--------|-------|
| Format | `cargo fmt --all` | ✅ Pass | No source changes required. |
| Lint | `cargo clippy --workspace --all-targets --all-features` | ❌ Fail | `clippy::never_loop` triggers on `src/core/wasm2uasm.rs:109`; this pre-existing lint must be resolved before CI gating (see log for full context). |
| Tests | `cargo test --workspace --all-features` | ✅ Pass | All unit and integration suites green; warnings only. |

**Next actions**: Address the clippy lint (or gate it) prior to release, then re-run the table above to confirm a fully green release gate.

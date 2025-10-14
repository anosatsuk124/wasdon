# Performance Baseline: linear_memory Translation

**Date**: 2025-10-14
**Branch**: 001-rust-wasm-webassembly
**Commit**: Pre-implementation baseline
**System**: Linux 6.6.87.2-microsoft-standard-WSL2

## Measurement Methodology

```bash
time cargo run --release --bin wasdon -- wasm/linear_memory.wasm
```

## Baseline Timing

| Fixture | Format | Status | Wall Clock Time | Notes |
|---------|--------|--------|-----------------|-------|
| linear_memory.wat | Text (WAT) | ❌ Error | 62ms | "magic header not detected" - WAT parsing not yet supported |
| linear_memory.wasm | Binary (WASM) | ✅ Success | **56ms** | Baseline for regression tracking |

## Constitution Threshold

**Maximum Allowed Regression**: ≤10% increase from baseline
**Target**: Post-implementation timing should be ≤61.6ms (56ms × 1.10)

## Notes

- Timing includes full `cargo run` overhead (minimal since already compiled in release mode)
- Current implementation parses WASM and logs intermediate representations
- No `.uasm` output generation yet (to be added in Phase 3)
- Measurements taken with warm filesystem cache for consistency

## Post-Implementation Comparison

_(To be filled after completing Phase 6 polish tasks)_

| Fixture | Format | Wall Clock Time | Δ from Baseline | Status |
|---------|--------|-----------------|-----------------|--------|
| linear_memory.wasm | Binary | TBD | TBD | ⏳ Pending |

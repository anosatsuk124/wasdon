# Specification: WASM coverage and minimal WASI support

## Vision

Expand the Wasdon translator from the current linear-memory demo into a governance-driven
pipeline that (1) inventories WebAssembly coverage, (2) implements the numeric/control
instruction set required by `wasm/linear_memory.wasm`, and (3) introduces minimal WASI
support (stdout logging and graceful process exit). The work must preserve deterministic
`.uasm` output, transparency via compatibility reports, and constitution guarantees around
tests and performance.

## Goals

- Deliver auditable artifacts (spec, roadmap, feature matrix) before modifying core code.
- Translate core numeric/control instructions so the `linear_memory` fixtures succeed.
- Ship minimal WASI host adapters (`fd_write`, `proc_exit`) with opt-in CLI policies.
- Maintain ≤10 % regression relative to the baseline command documented in
  `docs/perf/wasm-wasi-support-baseline.md`.

## Non-goals

- Full WASI coverage beyond `fd_write` and `proc_exit`.
- Support for advanced WASM proposals (SIMD, exception handling, reference types).
- UdonVM optimizations outside the instructions touched in this increment.

## Stakeholders

- Translator maintainers (Rust engineers)
- Documentation and roadmap owners
- WASI integration testers

## User Stories

### P1 — Governance: Feature Matrix Export (US1)

*As a maintainer, I need the CLI to emit a feature matrix so I can audit WASM coverage and
benchmark guardrails before approving new instruction support.*

Acceptance criteria:

1. `cargo run --bin wasdon -- --emit-feature-matrix <path>` writes a JSON payload matching
   the structures defined in `data-model.md`.
2. Matrix entries declare `status`, `minimum_version`, associated benchmark profiles, and
   WASI adapters.
3. Documentation (`docs/feature-matrix/README.md`) explains how to interpret the export
   and record updates in version control.
4. Unit tests exercise serialization/deserialization round-trips and required fields.

### P1 — Core Translation: Numeric & Control Profile (US2)

*As a VRChat world author, I need `wasm/linear_memory.wasm` (and related numeric fixtures)
to translate successfully so that basic arithmetic and control flow modules can run.*

Acceptance criteria:

1. Translator lowers `i32.const`, `global.get`, `i32.store` (+offset), `i32.load`
   (+offset), and `return` into valid Udon assembly.
2. A new `numeric` feature profile in the matrix marks these operators as
   `implemented` with linked fixtures.
3. Golden outputs in `uasm/core_numeric_suite.uasm` match translation results during
   integration tests.
4. Updated CLI `--feature-profile numeric` succeeds on the provided fixtures and
   produces a passing `CompatibilityReport`.

### P2 — Minimal WASI Adapters (US3)

*As a maintainer debugging WASI modules, I want minimal host adapters for
`wasi_snapshot_preview1::fd_write` and `proc_exit` so common logging and exit semantics
work without rejections.*

Acceptance criteria:

1. CLI flag `--wasi-policy minimal` lowers the above imports to Unity logging and a
   graceful stop, while other imports stay diagnostic.
2. Compatibility reports mark supported imports with `supportLevel: "minimal"`.
3. Integration fixture `wasm/wasi_fd_write_stub.wasm` emits the committed golden output.
4. Quickstart docs highlight the policy switch and expected behaviors.

## Functional Requirements

- Feature matrix types live under `src/core/feature_matrix/` with serialization helpers
  in `io.rs`.
- Translation pipeline recognizes feature profile + WASI policy flags from the CLI and
  threads them through execution state.
- Diagnostics surface unsupported instructions and unhandled WASI imports with
  actionable messages.

## Performance & UX Requirements

- Use the shell `time` builtin (documented in research.md) to ensure translations stay
  within ±10 % of the baseline elapsed times.
- Keep deterministic ordering in emitted `.uasm` artifacts to avoid regressions in
  golden comparisons.
- CLI must exit with non-zero status and emit compatibility details when encountering
  unsupported features outside the selected profile.

## Open Questions

- How should additional WASI imports be prioritized after `fd_write`/`proc_exit`?
- Do we need feature-matrix subcommands or JSON schema validation in future milestones?

## Milestones

1. **Foundational:** Spec (this document) and coverage roadmap committed; constitution
   gates ready to evaluate upcoming work.
2. **Governance:** Feature matrix data structures, CLI export, docs, and unit tests.
3. **Core Translation:** Numeric/control instruction lowering, fixtures, integration
   coverage, and documentation updates.
4. **Minimal WASI:** Host adapters, CLI policy, fixtures, documentation, and tests.
5. **Polish:** Diagnostics + plan updates, fmt/clippy clean, benchmarks refreshed.

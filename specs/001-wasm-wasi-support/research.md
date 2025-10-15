# Research Log

## Decision 1: Require explicit scope definition before full WASM implementation

- **Decision**: Block implementation until a detailed feature specification enumerates every missing WebAssembly section, instruction class, and runtime behavior that Wasdon must support; capture this as a prerequisite tasks.md item.
- **Rationale**: The current plan lacks `/specs/001-wasm-wasi-support/spec.md`, and without granular acceptance criteria we cannot map translator gaps or design validation artifacts. Attempting to implement “all remaining WASM spec” without scope control risks breaking existing MVP guarantees and violates Constitution principle P1’s expectation of deliberate refactors.
- **Alternatives considered**:
  - Proceeding with ad-hoc gap filling: rejected because the translator presently covers only bespoke helper functions (see Decision 2) and guessing remaining requirements would create unreviewable churn.
  - Copying the prior MVP spec verbatim: rejected since it targets `core`/`alloc` only and explicitly defers WASI; it does not answer the new mandate.

## Decision 2: Establish baseline translator coverage and gap catalog

- **Decision**: Use repository inspection to catalogue supported operators and declare everything beyond the existing linear-memory helper path as unsupported, to be scheduled via structured milestones.
- **Rationale**: `src/core/wasm2uasm.rs` only handles a handful of operators tied to `store_value`/`load_value`, and otherwise `bail!`s with “Unsupported WebAssembly operator” (e.g., lines 213-367 and 470+). Documenting this reality informs scope negotiation and highlights the need for staged instruction support (numeric ops, control flow, bulk memory, tables, etc.).
- **Alternatives considered**:
  - Assuming broad coverage: disproven by code search (`rg "Unsupported WebAssembly"`), showing explicit bulk-memory rejection.
  - Immediate rewrite of translator architecture: premature without clarified target subset and acceptance tests.

## Decision 3: Define minimal WASI subset for first-class support

- **Decision**: Limit “minimal WASI support” to Phase 1 priorities from `docs/wasi-roadmap.md`: implement `wasi_snapshot_preview1::fd_write` (stdout/stderr logging) and `proc_exit` (graceful termination), leaving other functions as diagnostics.
- **Rationale**: Roadmap explicitly ranks fd_write and proc_exit as high-value, medium-complexity starters while acknowledging broader WASI requires virtual filesystem and environment emulation. Constraining scope keeps effort tractable and aligns with VRChat platform limitations.
- **Alternatives considered**:
  - Broad WASI support (fd_read/path_*): rejected due to VRChat’s lack of filesystem support and high complexity.
  - Stub-only behavior: rejected because user request expects “minimum support,” implying real functionality for common cases.

## Decision 4: Confirm storage model remains stateless for minimal WASI

- **Decision**: Maintain stateless translator runtime; fd_write maps to Unity logging, and proc_exit manipulates control flow only, avoiding persistent storage or host filesystems.
- **Rationale**: Minimal WASI subset chosen in Decision 3 does not require file descriptors backed by disk or environment persistence. Keeping storage N/A prevents scope creep and respects VRChat sandbox constraints.
- **Alternatives considered**:
  - Introducing virtual FS for fd_write buffering: unnecessary, as stdout redirection can be handled via in-memory buffers or direct logging.
  - Persisting logs to files: impossible within VRChat runtime and violates determinism expectations.

## Decision 5: Testing strategy for expanded WASM/WASI support

- **Decision**: Author new fixtures in `wasm/` paired with golden `.uasm` outputs and add targeted unit tests plus fuzz seeds before implementing new instructions; include dedicated cases for fd_write/proc_exit plus representative arithmetic/control flow modules.
- **Rationale**: Constitution principle P2 mandates failing tests preceding implementation. Fixtures provide deterministic regression checks, and fuzz corpora guard against translator panics when parsing unfamiliar constructs.
- **Alternatives considered**:
  - Relying solely on integration testing: rejected because instruction-level expansion needs granular validation to triage failures quickly.
  - Deferring fuzz updates: rejected; new instruction decoding expands the parser surface and must be fuzzed.

## Decision 6: Benchmarking methodology for constitution compliance

- **Decision**: Reuse the established baseline approach (`/usr/bin/time -f "%E" cargo run --release --bin wasdon -- wasm/linear_memory.wat --output /tmp/linear_memory.uasm`) and extend with WASI-specific workloads once fixtures exist, ensuring ≤10% regression per P3.
- **Rationale**: Prior research (specs/001-rust-wasm-webassembly/research.md) already vetted this measurement; extending it maintains continuity. Adding WASI fixture timing checks ensures new host shims do not introduce unacceptable overhead.
- **Alternatives considered**:
  - Introducing new benchmarking tools: rejected to avoid additional dependencies and configuration churn.
  - Measuring debug builds: rejected due to high variance and non-representative performance.

## Baseline toolchain status

- `cargo fmt --all` succeeded without modifying the workspace.
- `cargo clippy --workspace --all-targets --all-features` failed. The hard failure stems from `clippy::never_loop` on `src/core/wasm2uasm.rs:109`, where a single-iteration `for` loop breaks immediately. Additional warnings remain in the crate (unused imports/variables, `clippy::match_ref_pats`, `clippy::new_without_default`, etc.), indicating broader cleanup debt.
- The prescribed `/usr/bin/time` binary is absent on this system; measurements were captured with the shell `time` builtin during baseline runs.

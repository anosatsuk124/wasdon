# Translator Upgrade Plan

This plan tracks the work required to emit faithful Udon Assembly for real-world
Rust/WASI binaries such as `example-wasi-01.wasm`. Items are grouped by
workstream with actionable checklists.

## Goals
- [ ] Produce UASM that reproduces stdout/stderr output for WASI `fd_write`
      calls emitted by Rust `println!`.
- [ ] Translate the full execution path of `example-wasi-01.wasm` without
      falling back to stubbed logging.
- [ ] Keep translations deterministic and compatible with existing fixtures.

## Constraints
- [ ] Maintain the CLI surface (flags, outputs) during the upgrade.
- [ ] Avoid regressing current linear-memory samples and fuzz targets.
- [ ] Keep code changes aligned with Rust 2021 style and existing module split.

## Workstream A – WASM Coverage Assessment
- [x] Catalogue every operator used by `example-wasi-01.wasm` (control flow,
      numeric, memory, table, call-family).
- [x] Document unsupported operators in `docs/index.md` with their frequency and
      priority.
- [x] Establish a minimal operator set that unlocks the current fixture.

### Workstream A Progress

#### Operators observed in `example-wasi-01.wasm`

| Operator | Count |
| --- | ---: |
| `local.get` | 5235 |
| `i32.const` | 3162 |
| `i32.add` | 1082 |
| `br_if` | 1028 |
| `local.set` | 974 |
| `block` | 875 |
| `local.tee` | 875 |
| `i32.load` | 841 |
| `i32.store` | 804 |
| `call` | 383 |
| `i32.and` | 332 |
| `br` | 316 |
| `i32.eqz` | 288 |
| `i32.sub` | 231 |
| `i64.store` | 201 |
| `i64.const` | 197 |
| `i32.or` | 171 |
| `i32.store8` | 170 |
| `i32.load8_u` | 155 |
| `global.set` | 143 |
| `i32.ne` | 129 |
| `i32.eq` | 122 |
| `i32.shr_u` | 107 |
| `loop` | 95 |
| `i32.lt_u` | 94 |
| `unreachable` | 93 |
| `i32.shl` | 86 |
| `i32.gt_u` | 85 |
| `i64.load` | 83 |
| `global.get` | 81 |
| `i64.extend_i32_u` | 81 |
| `return` | 81 |
| `call_indirect` | 77 |
| `select` | 69 |
| `i64.shl` | 45 |
| `i32.ge_u` | 44 |
| `i64.or` | 44 |
| `i32.le_u` | 37 |
| `i32.load8_s` | 31 |
| `i32.load16_u` | 28 |
| `i32.gt_s` | 27 |
| `memory.copy` | 24 |
| `i64.eq` | 22 |
| `i32.xor` | 20 |
| `br_table` | 16 |
| `i32.rotl` | 16 |
| `i32.wrap_i64` | 14 |
| `i32.lt_s` | 13 |
| `i32.mul` | 12 |
| `i64.and` | 12 |
| `i64.ne` | 10 |
| `i32.store16` | 8 |
| `drop` | 7 |
| `i64.load16_u` | 7 |
| `i32.clz` | 6 |
| `i64.add` | 5 |
| `i64.shr_u` | 5 |
| `i32.div_u` | 4 |
| `i32.le_s` | 4 |
| `i64.lt_u` | 4 |
| `i32.ctz` | 3 |
| `i64.mul` | 3 |
| `memory.fill` | 3 |
| `i32.ge_s` | 2 |
| `i64.load32_u` | 2 |
| `i32.extend8_s` | 1 |
| `i32.shr_s` | 1 |
| `i64.eqz` | 1 |
| `memory.grow` | 1 |
| `memory.size` | 1 |

#### Minimal operator subset to unblock the fixture

The following grouped operator set represents the smallest feature surface that
must be implemented (in addition to the existing support) to translate
`example-wasi-01.wasm` end-to-end:

- **Locals & stack**: `local.tee`, `drop`, `select`
- **Control flow**: `unreachable`, `call_indirect`
- **Memory access**: `i32.load8_u`, `i32.load8_s`, `i32.load16_u`, `i32.store8`,
  `i32.store16`, `memory.copy`, `memory.fill`, `memory.size`, `memory.grow`
- **64-bit linear memory**: `i64.const`, `i64.load`, `i64.store`,
  `i64.load16_u`, `i64.load32_u`
- **Arithmetic & bit ops (i32)**: `i32.and`, `i32.or`, `i32.xor`, `i32.mul`,
  `i32.div_u`, `i32.shl`, `i32.shr_u`, `i32.shr_s`, `i32.rotl`, `i32.clz`,
  `i32.ctz`, `i32.extend8_s`
- **Comparisons (i32)**: `i32.eq`, `i32.ne`, `i32.lt_u`, `i32.lt_s`, `i32.le_u`,
  `i32.le_s`, `i32.gt_u`, `i32.gt_s`, `i32.ge_u`, `i32.ge_s`
- **Arithmetic & bit ops (i64)**: `i64.add`, `i64.mul`, `i64.and`, `i64.or`,
  `i64.shl`, `i64.shr_u`, `i64.eq`, `i64.ne`, `i64.lt_u`, `i64.eqz`,
  `i64.extend_i32_u`, `i32.wrap_i64`

## Workstream B – Memory Initialisation & Linear Memory Model
- [x] Parse data sections and initial memory values into the UASM data segment.
- [x] Support `memory.init`, `data.drop`, and related bulk-memory fallbacks or
      provide graceful diagnostics if out of scope.
- [x] Provide helper utilities for copying byte buffers into `_memory`
      variables as part of `_start`.

### Workstream B Findings (current state)
- `translate_with_options` now collects `Payload::DataSection` entries, captures
  both active and passive segments, and replays active ones during `_start`.
- Data segment offsets are evaluated with a small constant-expression engine
  that honours previously imported/defined globals.
- Passive segments are retained for later use; `memory.init` now translates when
  destination/source/length operands resolve to literals, while dynamic cases
  still emit diagnostics. `data.drop` marks segments so subsequent initialisers
  trap during translation.
- Other bulk-memory operators (`memory.copy`, `memory.fill`, `table.*`) remain
  unsupported and continue to diagnose.

### Proposed implementation plan
1. Extend the const-expression evaluator to cover the remaining arithmetic used
   by Rust-generated relocations (`i32.shr_*`, `i32.and`, etc.).
2. Teach the translator how to lower runtime-driven `memory.init` by emitting
   Udon loops, falling back to diagnostics only when expressions stay dynamic.
3. Evaluate options for representing passive data segments as lazily populated
   arrays to minimise duplicated per-byte writes.

### Workstream B Implementation Notes
- Active data segments are replayed during `_start`, skipping zero bytes to keep
  the emitted code compact.
- Passive segments remain in-memory for translation-time evaluation; `data.drop`
  invalidates them for future `memory.init` handling.
- `memory.init` is currently supported when the operands are integer literals;
  dynamic copies are still surfaced as unsupported to highlight gaps before
  attempting loop emission in Udon.

## Workstream C – Instruction Semantics
- [ ] Implement integer stack machine primitives (`local.tee`, `local.set`,
      `global.set`, `select`, etc.).
- [ ] Add arithmetic and bitwise coverage for both `i32` and `i64`
      instructions used by the fixture.
- [ ] Support load/store variants (`i32.load8_u`, `i64.store`, alignment offsets,
      effective address maths).
- [ ] Flesh out control-flow translation (`block`, `loop`, `if`, `br_if`,
      `br_table`) with explicit labels that Udon can consume.

### Workstream C Current Gaps
- Stack-manipulation opcodes and `select` currently short-circuit to
  unsupported diagnostics, so value flow across branches is not preserved.
- Arithmetic lowering only covers the existing scalar subset and does not emit
  Udon helpers for the extended `i32`/`i64` operators required by
  `example-wasi-01.wasm`.
- Load/store translation still assumes aligned `i32.load`/`i32.store` access,
  leaving byte- and halfword-width variants unimplemented.
- Structured control flow simply records labels for future work; branching
  primitives fall back to logging instead of emitting runnable Udon.

### Workstream C Implementation Plan
1. Introduce a typed stack model in `src/core` that can record operand widths,
   locals, and globals, enabling `local.tee`/`select` without duplicating
   bookkeeping inside translators.
2. Extend the arithmetic matcher to cover the full `i32` set first, then reuse
   the scaffolding for the `i64` family, sharing helper emitters where possible.
3. Teach the memory translator to normalise effective addresses (base local +
   constant offset) and dispatch to width-specific Udon intrinsics while keeping
   alignment metadata for future optimisations.
4. Rework structured control flow translation so each `block`/`loop` introduces
   explicit labels, lowering `br_if`/`br_table` to Udon jumps that consume the
   typed stack and rethrow `unreachable` sites as traps.
5. Add fixture-driven tests under `tests/` that lock down the emitted Udon for
   simple arithmetic kernels, byte copies, and nested branching.

### Workstream C Notes
- Implementing the typed stack first keeps later arithmetic/control-flow work
  incremental and testable in isolation.
- Control-flow lowering must share label IDs with Workstream D to avoid
  duplicating call-site bookkeeping.
- Each newly supported opcode should update `docs/index.md` so workstreams stay
  aligned on diagnostic expectations.

## Workstream D – Call & Table Handling
- [ ] Model direct `call` with a workable call stack or inlining strategy that
      preserves return values.
- [ ] Design a representation for `call_indirect` and function tables (at least
      for the patterns emitted by Rust `lang_start` shims).
- [ ] Ensure imports vs. local function indices are resolved consistently when
      emitting UASM labels.

### Workstream D Current Gaps
- Direct `call` currently threads through a stub that assumes inlining; nested
  calls lose return values once a callee emits diagnostics.
- Indirect calls (`call_indirect`) surface as unsupported even when the target
  table contains a single entry, blocking the WASI start shim.
- Function index resolution lacks a unified view across imported modules and
  locally defined bodies, leading to mismatched labels in emitted assembly.

### Workstream D Implementation Plan
1. Define a lightweight call frame structure that captures operand stack depth,
   local snapshots, and the return label so direct calls can push/pop frames
   without relying on Rust recursion.
2. Emit Udon prologues/epilogues per function that marshal arguments from the
   typed stack into `_locals`, then resume the caller by restoring the frame.
3. Model tables in `src/core` as an indexed array of function labels populated
   during module parsing; translate `call_indirect` by bounds-checking the table
   index and indirect jumping to the resolved label.
4. Extend import resolution so function indices are normalised once during
   module initialisation, allowing both direct and indirect calls to share the
   same lookup logic.
5. Add integration tests covering the Rust `lang_start` shim and a synthetic
   indirect dispatch to ensure call frames round-trip values correctly.

### Workstream D Notes
- Table translation should reuse the bulk-memory diagnostics: when an indirect
  call cannot be resolved statically, the translator must emit a deterministic
  trap rather than silent logging.
- The call-frame design has to cooperate with Workstream C's typed stack so
  operands survive across call boundaries.
- Once direct and indirect calls stabilise, update the WASI fixtures to execute
  `_start` fully and capture stdout expectations.

## Workstream E – WASI Host Integration
- [ ] Enhance `fd_write` stub: read IO vectors, copy bytes from linear memory,
      decode UTF-8 (with error handling), and route stdout/stderr to appropriate
      Unity logging calls.
- [ ] Implement `environ_get` / `environ_sizes_get` minimal responses (matching
      Rust expectations) or supply deterministic placeholders.
- [ ] Expand `proc_exit` logic to communicate exit codes back to the hosting
      environment where feasible.

## Workstream F – Validation & Tooling
- [ ] Add golden UASM output for `example-wasi-01.wasm` under `uasm/`.
- [ ] Create integration tests that diff translator output against the golden
      file under both `--wasi-policy none` and `minimal`.
- [ ] Extend fuzz seeds with representative WASI binaries to guard against
      regressions.
- [ ] Run `cargo fmt`, `cargo clippy`, and `cargo test --workspace
      --all-features` as part of CI for each milestone.

## Workstream G – Documentation & Rollout
- [ ] Update `docs/wasi-roadmap.md` with the newly supported functions and
      remaining gaps.
- [ ] Document translation limitations and debugging tips in `docs/runbook/`.
- [ ] Prepare release notes summarising the new capabilities once the fixture
      succeeds end-to-end.

# Research Log

## Decision 1: Establish translation performance baseline

- **Decision**: Capture baseline wall-clock time with `/usr/bin/time -f "%E" cargo run --release --bin wasdon -- wasm/linear_memory.wat --output /tmp/linear_memory.uasm` prior to functional changes, rerunning post-implementation to ensure <=10% regression.
- **Rationale**: Using the system `time` command gives a reproducible human-readable elapsed time without introducing new tooling; release mode mirrors production usage and the `--output` flag prevents stdout pollution during measurement.
- **Alternatives considered**:
  - `hyperfine` benchmarking: rejected to avoid adding an external dependency and because single-run latency is sufficient for the constitution threshold.
  - Debug builds: rejected due to skewed timings and higher variance compared to `--release` builds.

## Decision 2: Map WASM linear-memory operations to Udon sequences

- **Decision**: Implement translation that allocates a `_stack` `SystemObjectArray` plus supporting scalars in the `.data` section, and emit `.code` instructions mirroring `uasm/linear_memory.uasm` (constructor call, indexed set/get, `UnityEngineDebug.__Log`).
- **Rationale**: The committed golden file documents the intended Udon semantics for the `linear_memory` example; matching its structure guarantees compatibility with existing VRChat workflows and provides a concrete regression target.
- **Alternatives considered**:
  - Directly lowering `i32.store`/`i32.load` into primitive stack operations: rejected because Udon VM requires managed object arrays for memory emulation in current tooling.
  - Deferring memory support and only handling globals: rejected because the feature request explicitly requires compiling the linear memory sample end-to-end.

## Decision 3: Parsing strategy with `wasmparser-nostd`

- **Decision**: Use `wasmparser::Parser` to stream payloads, then `FunctionBody::get_operators_reader` for each code section entry, converting to `ParsedData<Operator>` so existing `InterpretableAs` traits can drive Udon emission.
- **Rationale**: The crate is already integrated and the global-section handling follows this pattern; extending it to code sections minimizes new abstractions and keeps parsing deterministic.
- **Alternatives considered**:
  - Switching to `wasmparser::FunctionReader` high-level helpers: rejected to avoid additional allocations and because current code already expects the streaming interface.
  - Writing a custom WASM decoder: rejected as unnecessary and error-prone compared to the vetted `wasmparser` crate.

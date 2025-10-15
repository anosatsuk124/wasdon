# WASM/WASI Support Baseline

The `/usr/bin/time` utility referenced in the setup plan is not installed in this
environment, so the built-in `bash` `time` keyword was used with `TIMEFORMAT='%E'`
to capture wall-clock duration.

| Command | Result | Elapsed |
|---------|--------|---------|
| `cargo run --release --bin wasdon -- wasm/linear_memory.wat --output /tmp/linear_memory.uasm` | Fails: `magic header not detected` (text WAT not yet supported) | `0.096` |
| `cargo run --release --bin wasdon -- wasm/linear_memory.wasm --output /tmp/linear_memory.uasm` | Fails: `Unsupported WebAssembly operator: Return` | `0.078` |

No `.uasm` artifact was produced because both executions exited with
`ValidationFailure`. The recorded times still provide a baseline for the current
translator behavior.

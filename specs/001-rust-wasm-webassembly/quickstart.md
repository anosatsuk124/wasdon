# Quickstart: Translating `linear_memory`

1. **Build the workspace**
   ```bash
   cargo build --workspace
   ```
2. **Translate the text-format fixture**
   ```bash
   cargo run --release --bin wasdon -- wasm/linear_memory.wat --output target/linear_memory_text.uasm
   ```
3. **Translate the binary-format fixture**
   ```bash
   cargo run --release --bin wasdon -- wasm/linear_memory.wasm --output target/linear_memory_binary.uasm
   ```
4. **Compare results with the golden artifact**
   ```bash
   diff -u uasm/linear_memory.uasm target/linear_memory_text.uasm
   diff -u uasm/linear_memory.uasm target/linear_memory_binary.uasm
   ```
5. **Run integration and unit tests**
   ```bash
   cargo test --workspace --all-features
   ```
6. **Record performance baseline**
   ```bash
   /usr/bin/time -f "%E" cargo run --release --bin wasdon -- wasm/linear_memory.wat --output /tmp/linear_memory.uasm
   ```
   Document the elapsed time in the PR description to satisfy the constitution performance gate.

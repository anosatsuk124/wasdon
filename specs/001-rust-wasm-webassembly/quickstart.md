# Quickstart: Translating `core_alloc_minimal`

1. **Build the workspace**
   ```bash
   cargo build --workspace
   ```

2. **Translate the binary-format fixture**
   ```bash
   cargo run --release --bin wasdon -- wasm/core_alloc_minimal.wasm --output target/core_alloc_minimal.uasm
   ```

3. **Compare result with the golden artifact**
   ```bash
   diff -u uasm/core_alloc_minimal.uasm target/core_alloc_minimal.uasm
   ```
   No output means perfect match!

4. **Run integration and unit tests**
   ```bash
   cargo test --workspace --all-features
   ```

5. **Record performance baseline**
   ```bash
   /usr/bin/time -f "%E" cargo run --release --bin wasdon -- wasm/core_alloc_minimal.wasm --output /tmp/core_alloc_minimal.uasm
   ```
   Document the elapsed time in the PR description to satisfy the constitution performance gate.

6. **Optional: Translate without --output flag**
   ```bash
   cargo run --release --bin wasdon -- wasm/core_alloc_minimal.wasm
   ```
   This prints the generated UASM to stdout instead of writing to a file.

## WAT to WASM Conversion

If you need to convert WebAssembly text format (`.wat`) to binary format (`.wasm`), use the `wat2wasm` tool from WABT:

```bash
wat2wasm wasm/core_alloc_minimal.wat -o wasm/core_alloc_minimal.wasm
```

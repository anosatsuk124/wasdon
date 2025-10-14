# Diagnostic Catalog

This document catalogs all diagnostic messages emitted by the `wasdon` translator and provides mitigation guidance for common issues.

## Exit Codes

The translator uses the following exit codes to indicate different outcomes:

- **0 (Success)**: Translation completed successfully. The output `.uasm` file was generated without errors.
- **1 (Internal Error)**: An unexpected internal error occurred. This indicates a bug in the translator. Please report this issue with the input file and error message.
- **2 (Validation Failure)**: The input WebAssembly module contains features that are not supported in Udon assembly. See the diagnostic messages for specific unsupported features and mitigation guidance.

## Unsupported Features

### Bulk-Memory Extension

The bulk-memory proposal adds operations for efficiently manipulating memory and tables. These operations are not supported in Udon assembly.

#### memory.fill

**Error Message:**
```
Unsupported WebAssembly feature: memory.fill (bulk-memory extension).
This operation is not supported in Udon assembly.
Mitigation: Recompile your WebAssembly module without the bulk-memory proposal enabled.
```

**Explanation:** The `memory.fill` instruction fills a region of memory with a given byte value. Udon assembly does not have an equivalent bulk operation.

**Mitigation:**
- Recompile your Rust/C/C++ code with the bulk-memory feature disabled
- For `rustc`, use `-C target-feature=-bulk-memory` in your build flags
- For `wasm-ld`, add `--no-bulk-memory` to your linker flags

#### memory.copy

**Error Message:**
```
Unsupported WebAssembly feature: memory.copy (bulk-memory extension).
This operation is not supported in Udon assembly.
Mitigation: Recompile your WebAssembly module without the bulk-memory proposal enabled.
```

**Explanation:** The `memory.copy` instruction copies data from one memory region to another. Udon assembly requires element-by-element copies.

**Mitigation:** Same as `memory.fill` above.

#### memory.init

**Error Message:**
```
Unsupported WebAssembly feature: memory.init (bulk-memory extension).
This operation is not supported in Udon assembly.
Mitigation: Recompile your WebAssembly module without the bulk-memory proposal enabled.
```

**Explanation:** The `memory.init` instruction copies data from a passive data segment to memory.

**Mitigation:** Same as `memory.fill` above.

#### data.drop

**Error Message:**
```
Unsupported WebAssembly feature: data.drop (bulk-memory extension).
This operation is not supported in Udon assembly.
Mitigation: Recompile your WebAssembly module without the bulk-memory proposal enabled.
```

**Explanation:** The `data.drop` instruction prevents further use of a passive data segment.

**Mitigation:** Same as `memory.fill` above.

#### table.copy

**Error Message:**
```
Unsupported WebAssembly feature: table.copy (bulk-memory extension).
This operation is not supported in Udon assembly.
Mitigation: Recompile your WebAssembly module without the bulk-memory proposal enabled.
```

**Explanation:** The `table.copy` instruction copies elements from one table region to another.

**Mitigation:** Same as `memory.fill` above.

#### table.init

**Error Message:**
```
Unsupported WebAssembly feature: table.init (bulk-memory extension).
This operation is not supported in Udon assembly.
Mitigation: Recompile your WebAssembly module without the bulk-memory proposal enabled.
```

**Explanation:** The `table.init` instruction copies elements from a passive element segment to a table.

**Mitigation:** Same as `memory.fill` above.

#### elem.drop

**Error Message:**
```
Unsupported WebAssembly feature: elem.drop (bulk-memory extension).
This operation is not supported in Udon assembly.
Mitigation: Recompile your WebAssembly module without the bulk-memory proposal enabled.
```

**Explanation:** The `elem.drop` instruction prevents further use of a passive element segment.

**Mitigation:** Same as `memory.fill` above.

### Other Unsupported Operators

**Error Message:**
```
Unsupported WebAssembly operator: <operator_details>.
This operation is not yet supported in Udon assembly translation.
```

**Explanation:** The translator encountered a WebAssembly operator that has not been implemented yet.

**Mitigation:**
- Check if your code uses advanced WebAssembly features (SIMD, threads, exceptions, etc.)
- Simplify your code to use only basic WebAssembly MVP features
- Report the unsupported operator at https://github.com/anosatsuk124/wasdon/issues with details about your use case

## Compatibility Report Format

When a translation fails due to validation errors, the translator prints a compatibility report to stderr with the following sections:

```
=== Compatibility Report ===
Status: ValidationFailure
Runtime: <duration>ms

Unsupported Features:
  - <feature 1>
  - <feature 2>

Warnings:
  - <warning 1>
  - <warning 2>
```

### Status Field

- **Success**: Translation completed without errors
- **ValidationFailure**: Input contains unsupported features
- **InternalError**: Unexpected translator bug occurred

### Unsupported Features Section

Lists all WebAssembly features that prevented translation. Each entry includes:
- The specific operation or instruction that failed
- The WebAssembly proposal it belongs to (if applicable)
- Mitigation guidance

### Warnings Section

Lists non-blocking issues that may affect runtime behavior or performance:
- Large memory initializers
- WASI imports detected
- Performance degradation risks

## Common Compilation Flags

### Rust

To compile Rust code without unsupported features:

```bash
# Disable bulk-memory
cargo build --target wasm32-unknown-unknown --release \
  -Z build-std=core,alloc \
  -Z build-std-features= \
  --config 'target.wasm32-unknown-unknown.rustflags=["-C", "target-feature=-bulk-memory"]'
```

### C/C++ with Emscripten

```bash
# Disable bulk-memory
emcc -o output.wasm input.c \
  -s BULK_MEMORY=0 \
  -s STANDALONE_WASM
```

### Using wasm-opt

If you're post-processing with `wasm-opt`, disable bulk-memory optimizations:

```bash
wasm-opt --disable-bulk-memory input.wasm -o output.wasm
```

## Getting Help

If you encounter a diagnostic message that isn't documented here or need help resolving a validation failure:

1. Check the compatibility report for specific unsupported features
2. Review the mitigation guidance for each unsupported feature
3. Search existing issues at https://github.com/anosatsuk124/wasdon/issues
4. Open a new issue with:
   - The full diagnostic output
   - Your input `.wasm` or `.wat` file (if possible)
   - Your compilation command or build configuration
   - The expected behavior

## Future Support

Features currently marked as unsupported may be added in future releases. Check the roadmap at:
- `docs/wasi-roadmap.md` for WASI support plans
- GitHub milestones for bulk-memory and other proposal support

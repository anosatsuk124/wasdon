# Wasdon specs

## Conversion strategy

### Variables

See [Variables](./variable.md).

### Linear Memory

See [Linear Memory](./linear_memory.md).

## Unsupported WASM operators (sampled from `example-wasi-01.wasm`)

The following operators appear in the `example-wasi-01.wasm` fixture but are not
implemented by the current translator. Counts reflect their frequency in the
module and priorities reflect suggested implementation order (H = High,
M = Medium, L = Low).

| Operator | Count | Priority | Notes |
| --- | ---: | :---: | --- |
| `local.tee` | 875 | H | Needed for Rust-generated SSA lowering. |
| `i32.and` | 332 | H | Basic arithmetic path for control-flow masking. |
| `i64.store` | 201 | H | Required for storing 64-bit temporaries. |
| `i64.const` | 197 | H | Complements `i64.store` / pointer packing. |
| `i32.or` | 171 | H | Used in pointer arithmetic and flag ops. |
| `i32.store8` | 170 | H | Byte writes for strings/structs. |
| `i32.load8_u` | 155 | H | Byte reads for string data. |
| `i32.ne` | 129 | H | Conditional branches. |
| `i32.eq` | 122 | H | Conditional branches. |
| `i32.shr_u` | 107 | H | Shift logic for indices/flags. |
| `i32.lt_u` | 94 | H | Loop bounds and comparisons. |
| `unreachable` | 93 | H | Trap semantics for panic paths. |
| `i32.shl` | 86 | H | Offset calculations. |
| `i32.gt_u` | 85 | H | Bounds checks. |
| `i64.load` | 83 | H | Wide loads for slices/IOVec buffers. |
| `i64.extend_i32_u` | 81 | H | Widening conversions. |
| `call_indirect` | 77 | H | Rust lang_start vtable dispatch. |
| `select` | 69 | H | Branchless conditional selection. |
| `i64.shl` | 45 | M | Bit packing for I/O operations. |
| `i32.ge_u` | 44 | M | Additional comparison support. |
| `i64.or` | 44 | M | Bit packing for wide values. |
| `i32.le_u` | 37 | M | Bounds checks. |
| `i32.load8_s` | 31 | M | Signed byte reads. |
| `i32.load16_u` | 28 | M | Halfword reads. |
| `i32.gt_s` | 27 | M | Signed comparisons. |
| `memory.copy` | 24 | H | Bulk copy for buffers/strings. |
| `i64.eq` | 22 | M | 64-bit comparisons. |
| `i32.xor` | 20 | M | Bit manipulation. |
| `i32.rotl` | 16 | L | Miscellaneous bit rotations. |
| `i32.wrap_i64` | 14 | M | Downcasting from 64-bit. |
| `i32.mul` | 12 | H | Arithmetic for `println!` formatting. |
| `i64.and` | 12 | M | Bit masking. |
| `i64.ne` | 10 | M | 64-bit comparisons. |
| `i32.store16` | 8 | M | 16-bit writes. |
| `drop` | 7 | H | Stack management for unused results. |
| `i64.load16_u` | 7 | L | Narrow loads of 64-bit words. |
| `i32.clz` | 6 | L | Bit operations (low frequency). |
| `i64.add` | 5 | H | 64-bit pointer arithmetic. |
| `i64.shr_u` | 5 | M | Bit shifts for addresses. |
| `i32.div_u` | 4 | M | Division logic. |
| `i32.le_s` | 4 | M | Signed comparison. |
| `i64.lt_u` | 4 | M | Unsigned comparison. |
| `i32.ctz` | 3 | L | Bit operations. |
| `i64.mul` | 3 | M | 64-bit arithmetic. |
| `memory.fill` | 3 | H | Buffer initialisation. |
| `i64.load32_u` | 2 | L | Rare 64-bit load variant. |
| `i32.extend8_s` | 1 | L | Sign extension. |
| `i32.shr_s` | 1 | M | Signed shift. |
| `i64.eqz` | 1 | H | Loop checks in Rust runtime. |
| `memory.grow` | 1 | M | Memory management. |
| `memory.size` | 1 | M | Memory queries. |

> Partial support: `memory.init` and `data.drop` now translate when the
> destination/source/length operands resolve to integer literals at compile
> time. Dynamic bulk-memory operations still emit diagnostics.

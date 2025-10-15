# WASI Support Roadmap

This document outlines the current state of WASI (WebAssembly System Interface) support in the `wasdon` translator and plans for future implementation.

## Current Status

**WASI Support: Minimal Implementation (Phase 1)**

The translator now supports minimal WASI functionality via the `--wasi-policy` flag:

- **`--wasi-policy none`** (default): Detection only - imports are reported but not implemented
- **`--wasi-policy minimal`**: Phase 1 functions (`fd_write`, `proc_exit`) are mapped to Unity logging

### Minimal Policy Behavior

When `--wasi-policy minimal` is specified, the translator will:

1. Successfully parse and translate the entire module
2. Map supported WASI functions to Unity/VRChat equivalents:
   - `fd_write` → `UnityEngine.Debug.Log` (with warnings for stderr)
   - `proc_exit` → Logs termination message
3. Report unsupported WASI functions as diagnostic-only
4. List all WASI imports with their support level in the compatibility report
5. Exit with status code 0 (success) if no other errors occur

### None Policy Behavior (Default)

When `--wasi-policy none` or no flag is specified, the translator will:

1. Successfully parse and translate non-WASI parts of the module
2. List all detected WASI imports in the compatibility report
3. Add a warning recommending review of this roadmap document
4. Exit with status code 0 (success) if no other errors occur

This allows developers to understand which WASI functions their modules depend on and plan for future support.

## Detected WASI Modules

The translator automatically detects imports from the following module namespaces:

- `wasi_snapshot_preview1` - WASI Preview 1 (most common)
- `wasi_unstable` - Early experimental WASI
- `wasi` - Generic WASI namespace

## Common WASI Functions

Based on analysis of Rust and C/C++ WebAssembly outputs, here are the most frequently used WASI functions:

### File Descriptor Operations
- `fd_write` - Write to a file descriptor (e.g., stdout, stderr)
- `fd_read` - Read from a file descriptor (e.g., stdin)
- `fd_close` - Close a file descriptor
- `fd_seek` - Seek to a position in a file
- `fd_prestat_get` - Get pre-opened directory information
- `fd_prestat_dir_name` - Get pre-opened directory name

### Environment Operations
- `environ_get` - Get environment variables
- `environ_sizes_get` - Get count and buffer size of environment variables
- `args_get` - Get command-line arguments
- `args_sizes_get` - Get count and buffer size of command-line arguments

### Process Operations
- `proc_exit` - Terminate the process with an exit code
- `proc_raise` - Send a signal to the process

### Time Operations
- `clock_time_get` - Get the current time
- `clock_res_get` - Get the resolution of a clock

### Path Operations
- `path_open` - Open a file or directory
- `path_create_directory` - Create a directory
- `path_remove_directory` - Remove a directory
- `path_filestat_get` - Get file metadata
- `path_unlink_file` - Remove a file

## Implementation Priorities

### Phase 1: Essential I/O ✅ **IMPLEMENTED**

**Target**: Basic console output for debugging

**Functions implemented:**
- ✅ `fd_write` - Mapped to VRChat logging (UnityEngine.Debug.Log)
- ✅ `proc_exit` - Graceful program termination with logging

**Use cases:**
- `println!()` and `eprintln!()` in Rust
- `printf()` and `fprintf(stderr, ...)` in C
- Basic debugging output

**Implementation status:** Complete - Available via `--wasi-policy minimal`

**Known limitations:**
- No actual file descriptor buffering
- `fd_read` returns error code (not implemented yet)
- `environ_sizes_get` returns error code (not implemented yet)

### Phase 2: Environment Access (Medium Priority)

**Target**: Read-only access to configuration

**Functions to implement:**
- `environ_get` / `environ_sizes_get` - Map to VRChat world parameters
- `args_get` / `args_sizes_get` - Support passing parameters to WASM programs

**Use cases:**
- Configuration via environment variables
- Command-line style parameter passing
- Feature flags and runtime settings

**Estimated complexity:** Medium - requires serialization and parameter mapping

### Phase 3: Time Operations (Medium Priority)

**Target**: Non-deterministic time access

**Functions to implement:**
- `clock_time_get` - Map to Unity Time.time or DateTime
- `clock_res_get` - Return appropriate resolution

**Use cases:**
- Animation timing
- Rate limiting
- Timestamping events

**Estimated complexity:** Low - direct mapping to Unity time APIs

**Caveats:** May introduce non-determinism if used in game logic

### Phase 4: File I/O (Low Priority / Future)

**Target**: Virtual filesystem for persistent data

**Functions to implement:**
- `fd_read`, `fd_close`, `fd_seek`
- `path_*` operations for file management

**Use cases:**
- Loading configuration files
- Reading game data
- Persistent storage

**Estimated complexity:** High - requires virtual filesystem implementation

**Blockers:**
- VRChat restrictions on persistent storage
- Sandboxing requirements
- Performance implications

## Implementation Approach

### Mapping Strategy

WASI functions will be mapped to VRChat/Unity equivalents where possible:

| WASI Function | VRChat/Unity Mapping | Notes |
|---------------|---------------------|-------|
| `fd_write(1, ...)` | `UnityEngine.Debug.Log` | stdout → Unity console |
| `fd_write(2, ...)` | `UnityEngine.Debug.LogError` | stderr → Unity errors |
| `proc_exit` | Program termination flag | No direct VRChat equivalent |
| `clock_time_get` | `UnityEngine.Time.time` | Monotonic clock |
| `environ_get` | World parameters | Custom mapping |

### Compatibility Modes

The translator currently supports the following WASI policies via `--wasi-policy`:

1. **None** (default): Detection only - WASI imports are reported but not translated
2. **Minimal**: Phase 1 functions (`fd_write`, `proc_exit`) are implemented, others return error codes

Future policies may include:

3. **Full**: Complete WASI Preview 1 support (when all phases are implemented)
4. **Custom**: Selectively enable specific WASI function groups

## Testing WASI Support

When WASI functions are implemented, they will be tested using:

1. **Unit tests**: Individual WASI function implementations
2. **Integration tests**: Rust/C programs that use WASI for I/O
3. **Golden output tests**: Ensure deterministic behavior where applicable
4. **VRChat runtime tests**: Verify actual in-world behavior

## Monitoring WASI Usage

The translator's compatibility report helps track WASI usage across your WebAssembly modules. When translating a module, check the report for:

```
WASI Imports:
  - wasi_snapshot_preview1::fd_write
  - wasi_snapshot_preview1::proc_exit

Imports Summary:
  wasi_snapshot_preview1: 2 function(s)

Warnings:
  - WASI imports detected. Consider reviewing docs/wasi-roadmap.md for future support plans.
```

This information helps prioritize which WASI functions to implement first based on real-world usage.

## Contributing

If you need specific WASI functionality for your project:

1. **Report your use case**: Open an issue describing which WASI functions you need and why
2. **Provide examples**: Share WebAssembly modules (or source code) that demonstrate the usage
3. **Contribute implementations**: Follow the implementation strategy above and submit a PR

## References

- [WASI Specification](https://github.com/WebAssembly/WASI)
- [WASI Preview 1 API](https://github.com/WebAssembly/WASI/blob/main/phases/snapshot/docs.md)
- [VRChat Udon Documentation](https://creators.vrchat.com/worlds/udon/)
- [Unity Scripting Reference](https://docs.unity3d.com/ScriptReference/)

## Changelog

- **2025-10-15**: Phase 1 WASI support implemented
  - Added `--wasi-policy` CLI flag (none|minimal)
  - Implemented `WasiHostAdapter` framework
  - Implemented `fd_write` mapping to Unity Debug.Log
  - Implemented `proc_exit` with termination logging
  - Added comprehensive unit tests for WASI module
  - Updated compatibility reports to show support levels

- **2025-10-14**: Initial roadmap created
  - WASI detection implemented
  - Compatibility reporting added
  - Prioritized high-value functions for Phase 1

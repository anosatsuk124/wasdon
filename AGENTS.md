# Repository Guidelines

## Project Structure & Module Organization
- `src/` is the primary crate; `src/core/` holds translation primitives, `src/wasm/` handles parsing, and `src/udon/uasm/` emits Udon assembly; the CLI lives in `src/bin/translator/main.rs`.
- `crates/parser-implementer-macro/` contains shared proc-macros; update its `Cargo.toml` when adding derive helpers.
- `fuzz/` hosts libFuzzer targets; sample inputs sit in `wasm/`, and expected outputs in `uasm/`; keep docs-in-progress under `docs/`.

## Build, Test, and Development Commands
- `cargo build --workspace` builds translator, macro crate, and fuzz harness; add `--features std` to include logging.
- `cargo run --bin wasdon -- wasm/linear_memory.wat` runs the translator on a WASM/WAT file; swap in your own `.wasm`.
- `cargo fmt --all` enforces formatting, and `cargo clippy --workspace --all-targets --all-features` should be clean before pushing.

## Coding Style & Naming Conventions
- Target Rust 2021 defaults: 4-space indentation, `snake_case` modules/functions, `CamelCase` types, `SCREAMING_SNAKE_CASE` consts.
- Favor `anyhow::Result` returns and meaningful error chains; reach for `unwrap` only inside tests or clearly infallible code.
- Keep translator stages decoupled by placing shared macros in `crates/` and mirroring filenames across modules and tests.

## Testing Guidelines
- `cargo test --workspace` covers unit tests; include `--all-features` when touching logging paths or feature-gated code.
- Exercise fuzz targets with `cargo fuzz run translating_wasm2udon_validation`; grow corpora under `fuzz/corpus/translating_wasm2udon_validation/`.
- Name tests after the rule they validate (e.g., `parses_memory_section`) and reuse `wasm/` fixtures to reflect real binaries.

## Commit & Pull Request Guidelines
- Use imperative, prefixed subjects (`feat: add wasm section parser`) capped near 60 chars; expand reasoning in the body.
- Reference issues or TODOs and list the commands or `.uasm` outputs used for validation.
- PR descriptions should call out behavioral changes, new assets, and any follow-up work; request review from module stakeholders early.

## Configuration Tips
- Enable verbose logging with `RUST_LOG=wasdon=info cargo run --features std -- <file.wasm>`.

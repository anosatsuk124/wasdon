<!--
Sync Impact Report
- Version change: N/A -> 1.0.0
- Modified principles: Initial adoption
- Added sections: Core Principles, Engineering Standards, Delivery Workflow, Governance
- Removed sections: Placeholder principles IV-V
- Templates requiring updates:
  - UPDATED .specify/templates/plan-template.md
  - UPDATED .specify/templates/spec-template.md
  - UPDATED .specify/templates/tasks-template.md
  - PENDING .specify/templates/agent-file-template.md (awaits population by automation)
- Follow-up TODOs: None
-->

# Wasdon Constitution

## Core Principles

### P1. Code Quality Safeguards

- Contributors MUST keep translator modules idiomatic Rust 2021, respecting the established module split (`src/core`, `src/wasm`, `src/udon`, CLI binaries).
- Every change MUST pass `cargo fmt --all` and `cargo clippy --workspace --all-targets --all-features` before review; failures block merge until resolved.
- Non-trivial control-flow or translation logic MUST include either rustdoc or concise inline commentary capturing intent and assumptions.

Rationale: Sustained code quality keeps the translator maintainable, allows new back ends to reuse primitives, and prevents regressions in the Udon emission pipeline.

### P2. Test-Driven Verification

- New behavior MUST land with automated coverage: extend existing unit tests or add new ones so that failing tests precede implementation.
- `cargo test --workspace --all-features` MUST succeed locally and in CI; fixture-based expectations in `wasm/` and `fuzz/corpus/**` MUST be updated when translator behavior legitimately changes.
- Golden `.uasm` outputs MUST accompany functional changes to ensure reviewers can validate semantic deltas quickly.

Rationale: Rigorous tests prove translator correctness across WASM features and protect the fuzzing surface from regressions.

### P3. Experience & Performance Integrity

- The `wasdon` CLI MUST retain documented argument signatures, exit codes, and stdout/stderr contracts; any deviation requires documentation updates in `README.md` before merge.
- Translator runs MUST remain deterministic: identical inputs produce byte-for-byte identical `.uasm` outputs across supported platforms.
- Contributors MUST measure translation time for `wasm/linear_memory.wat` (or successor baseline) and describe the delta in PRs; regressions exceeding 10% wall-clock time MUST ship with mitigation or an approved exception.

Rationale: Stable ergonomics and predictable performance keep Wasdon trustworthy for VRChat deployment and prevent runtime surprises for creators.

## Engineering Standards

- Follow repository conventions: keep shared macros inside `crates/parser-implementer-macro`, uphold naming guidance (snake_case functions, CamelCase types, SCREAMING_SNAKE_CASE consts).
- Lint, style, and formatting checks (`cargo fmt`, `cargo clippy`) are non-negotiable pre-merge gates.
- Feature work MUST document architecture impacts in `/specs` artifacts, including updates to diagrams or quickstarts when APIs shift.
- Logging behind the `std` feature MUST default to structured output and respect `RUST_LOG`.

## Delivery Workflow

- Plans (`plan.md`) MUST include a Constitution Check detailing compliance with Principles P1-P3 before execution begins.
- Specs MUST articulate measurable UX and performance requirements that map to automated tests.
- Implementation tasks MUST front-load foundational work (formatting, linting, baseline benchmarks) before feature code, and capture required test artifacts explicitly.
- Code review approval requires demonstrable adherence to this constitution (checks linked, benchmarks posted, golden outputs attached).

## Governance

- This constitution supersedes conflicting process documents; deviations require a documented exception approved by the maintainer team.
- Amendments require an RFC documenting the proposed change, evidence of principle adherence, and consensus from at least two maintainers.
- Versioning follows semantic rules: MAJOR for principle removal/overhaul, MINOR for new principles or sections, PATCH for clarifications.
- Conduct quarterly compliance reviews covering formatter adherence, test coverage drift, CLI UX consistency, and benchmark trends; record outcomes in `/docs`.
- Store all ratified amendments under version control to preserve traceability.

**Version**: 1.0.0 | **Ratified**: 2025-10-14 | **Last Amended**: 2025-10-14

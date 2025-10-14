# Implementation Plan: [FEATURE]

**Branch**: `[###-feature-name]` | **Date**: [DATE] | **Spec**: [link]
**Input**: Feature specification from `/specs/[###-feature-name]/spec.md`

**Note**: This template is filled in by the `/speckit.plan` command. See `.specify/templates/commands/plan.md` for the execution workflow.

## Summary

[Extract from feature spec: primary requirement + technical approach from research]

## Technical Context

**Language/Version**: Rust 1.75 (Edition 2021) unless feature dictates otherwise  
**Primary Dependencies**: `wasdon` crates (`src/core`, `src/wasm`, `src/udon`), `parser-implementer-macro` (extend if required)  
**Storage**: N/A (update if feature adds persistence)  
**Testing**: `cargo test --workspace --all-features`, fuzz targets in `fuzz/` when applicable  
**Target Platform**: CLI translator targeting UdonVM-compatible WASM  
**Project Type**: Single workspace with translator + proc-macro crate  
**Performance Goals**: Maintain or improve baseline translation time for `wasm/linear_memory.wat` (document measurement plan)  
**Constraints**: Preserve deterministic `.uasm` output, respect VRChat runtime limits, capture regression thresholds (<10% allowed without mitigation)  
**Scale/Scope**: Document impacted modules and expected surface area (LOC touched, new commands, fuzz corpus growth)

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- [ ] **P1 Code Quality Safeguards**: Identify affected modules and confirm formatter/linter status; note any required refactors to keep code idiomatic.
- [ ] **P2 Test-Driven Verification**: Specify new or extended tests (unit, integration, fuzz) that will fail before implementation and outline golden `.uasm` artifacts to update.
- [ ] **P3 Experience & Performance Integrity**: Describe CLI UX impact, required doc updates, and the benchmark plan for translation throughput (include baseline measurement target).

## Project Structure

### Documentation (this feature)

```
specs/[###-feature]/
├── plan.md              # This file (/speckit.plan command output)
├── research.md          # Phase 0 output (/speckit.plan command)
├── data-model.md        # Phase 1 output (/speckit.plan command)
├── quickstart.md        # Phase 1 output (/speckit.plan command)
├── contracts/           # Phase 1 output (/speckit.plan command)
└── tasks.md             # Phase 2 output (/speckit.tasks command - NOT created by /speckit.plan)
```

### Source Code (repository root)
<!--
  ACTION REQUIRED: Replace the placeholder tree below with the concrete layout
  for this feature. Delete unused options and expand the chosen structure with
  real paths (e.g., apps/admin, packages/something). The delivered plan must
  not include Option labels.
-->

```
# [REMOVE IF UNUSED] Option 1: Single project (DEFAULT)
src/
├── models/
├── services/
├── cli/
└── lib/

tests/
├── contract/
├── integration/
└── unit/

# [REMOVE IF UNUSED] Option 2: Web application (when "frontend" + "backend" detected)
backend/
├── src/
│   ├── models/
│   ├── services/
│   └── api/
└── tests/

frontend/
├── src/
│   ├── components/
│   ├── pages/
│   └── services/
└── tests/

# [REMOVE IF UNUSED] Option 3: Mobile + API (when "iOS/Android" detected)
api/
└── [same as backend above]

ios/ or android/
└── [platform-specific structure: feature modules, UI flows, platform tests]
```

**Structure Decision**: [Document the selected structure and reference the real
directories captured above]

## Complexity Tracking

*Fill ONLY if Constitution Check has violations that must be justified*

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| [e.g., 4th project] | [current need] | [why 3 projects insufficient] |
| [e.g., Repository pattern] | [specific problem] | [why direct DB access insufficient] |

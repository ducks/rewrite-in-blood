---
name: rib-assess
description: Decide whether moving a boundary is worthwhile
---

# Decide whether moving a boundary is worthwhile

Before implementation read constraints, caller budget and compatibility.json. Declare reviewed files with assess --file and separate observations from judgments. Evaluate FFI, WASM, UI, production, secrets and unaudited dependencies. Name the smallest evidence that would change each judgment.

## Judgment

Extract a parser while keeping mandatory credential storage. A package with a similar name cannot establish backend parity.

Write assessment.md with benefit, rollback and proceed, extract, investigate or retain reasons. Stop on retain or assessment-only. Spike unknown blockers in isolation.

Next when applicable → [rib-inventory](../rib-inventory/SKILL.md)

For a registry lead, inspect `compatibility show top.ORDER --run OLD`. Compare the caller, domain, version, target and exclusions with the requirement. A matching package name alone proves nothing. A Unicode caller still needs investigation even after ASCII ranking passed. Record the gap with `assess . --capability top.ORDER --requirement 'Unicode collation' --observation OLD`. Require a fresh local case. Retaining a resolver can be the right decision. Document the decoded value interface and how to restore the original caller.

Given a scan, use `candidates SCAN --limit 3` and `explain SCAN stamp`. Check the caller, evidence paths, exact domain and alternative. Keep the timestamp provider in Rust when the pilot would otherwise own a clock. A timestamp parameter is a proposed change requiring a baseline. A test reference is not a pass. If no candidate qualifies, identify the one missing input or keep the caller. Send only a selected boundary to rib-plan.

For a value-only lease decision inspect [rib-bridge](../rib-bridge/SKILL.md). Reject a delivery write until commit is separated.

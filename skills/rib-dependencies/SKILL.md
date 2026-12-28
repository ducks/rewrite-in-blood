---
name: rib-dependencies
description: Decide what stays outside the port
---

# Decide what stays outside the port

For each import read manifests and runtime calls. Classify std coverage, packages, retained services and missing integrations by observable behavior. Verify version and license constraints.

## Judgment

Retain credential access behind an existing caller. An HTTP client alone cannot replace a hosted SDK.

Write compatibility rows and spike criteria. Stop when mandatory dependencies have no safe fallback.

Next when applicable → [rib-plan](../rib-plan/SKILL.md)

For dependency removal use `analyze APP --goal replace-dependency --dependency time --output SCAN`. Report imports separately from calls. Check any supplied observations against the operation, exact domain, version, binary, platform and comparison rules. Keep an unresolved callback under investigation even with a related tested property. Return a retained path and a caller probe to rib-assess if removal remains uncertain.

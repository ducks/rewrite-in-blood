---
name: rib-verify
description: Compare independent raw observations
---

# Compare independent raw observations

After native build, read property IDs and capture provenance. Feed identical bytes to separate executables, then verify saved streams, status and relevant files. Count distinct exercised properties and name omissions.

## Judgment

Equal stdout with status 2 versus 0 fails. Sorting both streams would hide an ordering bug.

Archive evidence.json and report first differing byte. Stop on incomplete execution. Route mismatches to repair and matches to review.

Next when applicable → [rib-repair](../rib-repair/SKILL.md)

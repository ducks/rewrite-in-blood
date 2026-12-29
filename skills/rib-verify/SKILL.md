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

On compiler change read only the frozen run and requested trusted path. Use `recheck --baseline OLD --toolchain /opt/blood/bin/blood --output NEW`, then `regression report OLD NEW`. Check binary identity, property rows, stderr, exit, files and independent expectations. An identical compiler gives a repeat. A missing tool leaves the result open. If equal streams violate expectations, record a contract conflict. Send the first new difference and retry to repair without touching either implementation.

Compare ordered delivery IDs, decision origin and real call counts. Reverify a changed host, artifact, platform or protocol before [selection](../rib-shadow/SKILL.md).

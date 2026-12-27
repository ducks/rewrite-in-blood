---
name: rib-testing
description: Design evidence with explicit limits
---

# Design evidence with explicit limits

When selecting cases, inspect contract partitions. Pair examples with deterministic generated inputs, save seeds and raw bytes, and isolate optional bounded model checks from native observations.

## Judgment

Exhaust a tiny generation range then test upper bounds separately. Model success says nothing about CLI encoding.

Record case matrix and omissions. Stop when a harness accepts a deliberate mutation.

Next when applicable → [rib-plan](../rib-plan/SKILL.md)

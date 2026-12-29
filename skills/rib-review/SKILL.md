---
name: rib-review
description: Judge residual risk and reversibility
---

# Judge residual risk and reversibility

Before recommending use, read current digests, failures, untested properties and recovery plan. Recheck caller assumptions and separate sample coverage from operational readiness.

## Judgment

Batch order can pass while cancellation remains unknown. Do not infer distributed FIFO.

Write decisions.md with owner, residual risks and rollback trigger. Stop for stale inputs or unreviewed integration.

Next when applicable → [rib-report](../rib-report/SKILL.md)

Compatibility evidence covers a specific target and protocol. Check the receipt and fresh [caller rollback](../rib-shadow/SKILL.md) before drawing conclusions.

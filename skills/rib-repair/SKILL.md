---
name: rib-repair
description: Reduce a regression without moving the goal
---

# Reduce a regression without moving the goal

When verify fails, inspect both raw outcomes. Keep the initial case. Delete one record at a time only while the same property and failure category survive. Add the minimum as a permanent test.

## Judgment

Two reversed IDs expose lexical ties. A one-line parse error is a different bug.

Record hypothesis and before and after runs. Fix target only, repeat focused then full verification. Stop if intended behavior is disputed.

Next when applicable → [rib-verify](../rib-verify/SKILL.md)

If the same target starts failing, preserve both runs and reproduce before editing. Inspect `report NEW`, the retry and reduced.txt. For a ranking witness use `corpus run top --negative --output WITNESS` separately to test the detector. A timeout cannot demonstrate a tie violation. Reject a reduction that changes property, failing side or failure class. Record intermittent results and escalate for review before any code change.

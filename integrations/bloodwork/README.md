# Bloodwork context comparison

This adapter consumes a fresh Bloodwork schema 1 preparation bundle. Tested with ducks/bloodwork at 9ce052c7bfe1361c170460315fae3f6c054ec9b1, task 002-word-frequency. Bloodwork currently supplies simulated evaluations. This adapter prepares four conditions and compares independently scored results. It never submits code or calls a model.

```sh
cargo build --locked
work=$(mktemp -d)
(cd ../bloodwork && target/release/bloodwork eval prepare 002-word-frequency --language blood --output "$work/input")
python3 integrations/bloodwork/study.py prepare "$work"/input/* "$work/study" --cli target/debug/rewrite-in-blood
python3 -B integrations/bloodwork/test_study.py target/debug/rewrite-in-blood
```

Expose only one workspace to each isolated agent. Keep sibling arms, grading fixtures, checksums and templates inaccessible. Give every arm the same instructions to solve task.json using the supplied Markdown if present. A gets public task files only. B adds the migration guide, C the pinned official skill and D both. For tasks with a specification, all arms include the public specification and scenario schema. No linked documents are fetched. Preserve the upstream MIT notice from upstream/anomaly/LICENSE with any redistributed context.

The manifest records exact input identities. Each template keeps the simulated marker. The offline test uses temporary synthetic records to exercise rejection and scoring. Never relabel a mock result as a live evaluation.

After a trusted external evaluator supplies a full schema 1 evaluation.json alongside each template, run `python3 integrations/bloodwork/study.py compare "$work/study"`. Run this against the pristine context tree with submissions kept separately. The adapter checks comparison fields, workspace hashes, condition assignments, model and budget agreement. It cannot authenticate results. Keep sampling, repair limits and test access constant externally. B minus A and D minus C are differences in acceptance fractions for one matched set. Repeat across tasks and seeds before drawing conclusions. The example task tests coding guidance only. A controlled migration study needs source-backed tasks and an isolated live evaluator.

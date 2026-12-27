# Donor compatibility

## Keep a baseline

A run tests one embedded target, one extracted original and a finite set of inputs. Each original is MIT licensed and pinned at a clean revision. The Rust adapter includes the extracted function unchanged, decodes stdin and frames the return value. All three depend only on std. No checkout, DNS queries, credentials or model calls are involved. Date-ver's JavaScript implementation would have required a new reference runtime. These three Rust slices have existing callers and small dependency closures.

| ID | Source and revision | Properties | Native results | Mutation witness | Boundary to retain |
|---|---|---|---|---|---|
| [top](../corpus/top/README.md) | github-yearly-summary 176a44a | ORDER, LIMIT, FIELDS | 13/13 | z 1 then a 1 emits a first. Reversed comparison emits z first | Collection and Unicode names |
| [dns](../corpus/dns/README.md) | MailOps 37c722e | ORDER, UNIQUE, FILE | 11/11 | x twice yields one line. Dropping dedup writes an extra x at byte 2 | Resolver and wire decoding |
| [ranks](../corpus/ranks/README.md) | Bloodwork 9ce052c | RANK, SAMPLES | 11/11 | Nine zeros and a one yield 0,1,1. P90 yields 0,0,1 | Scheduling and tracing |

Observed on x86_64 Linux with rustc 1.100.1 and Blood 0.0.23 (#1b505c10, store vintage #ce5d0f30). No differences in the corrected runs. Only same-version repeats have been observed. The ports are worked examples, with tests authored alongside them. No autonomous performance conclusion follows.

Run from an empty directory with the installed binary on PATH. Use absolute paths for explicitly selected trusted compilers. The default `blood` uses trusted PATH locations. No automatic installs.

```sh
rewrite-in-blood corpus list
rewrite-in-blood corpus show top
rewrite-in-blood corpus run top --output old
rewrite-in-blood verify old
rewrite-in-blood corpus run top --negative --output fault
cat fault/reduced.txt
rewrite-in-blood report fault --json
rewrite-in-blood corpus run top --output repaired
rewrite-in-blood verify repaired
```

To check all three from the repository, use `make donor-integration`. For the short native demo use `make donor-demo`. Both print the temporary evidence path. An excerpt from a live run follows.

```text
Repaired 13 rustc 1.100.1 (20ddd0171 2026-11-25) blood 0.0.23 (#1b505c10, store vintage #ce5d0f30)
top.ORDER Positive counts descend; equal counts sort by ascending key before truncation. matches_tested_cases
rule Equal timestamps dispatch in acceptance order.
original {'assessment': 'candidate_regression', 'delivered': [3, 3], 'source': 'z\na\nb\n', 'target': 'a\nz\nb\n'}
```

The dispatch demonstration is the earlier Go example. Run `rewrite-in-blood corpus dispatch --output fifo` to see the two-order input, repaired output and a simulated shared fault using the observed faulty bytes. File comparison is exercised by `corpus run dns --negative --output duplicate`. Compare duplicate/{source,target}/repeat/files/records.txt.

## Upgrade one toolchain at a time

```sh
rewrite-in-blood corpus run top --toolchain /opt/old/bin/blood --output first
rewrite-in-blood recheck --baseline first --toolchain /opt/new/bin/blood --output second
rewrite-in-blood regression report first second
rewrite-in-blood report second --json
rewrite-in-blood verify second
```

Repeat recheck with another path and fresh output for each compiler. To test another compiler in the Make demo, set SECOND_BLOOD to its absolute path. The baseline remains unchanged. To adopt a different baseline, record the old and new run hashes, reviewer and reason in your decision log and explicitly pass the new path next time.

Recheck reuses validated original captures and builds the same Blood bytes in a fresh package with an isolated cache. The CLI compares version probes outside and inside the package. It records literal Nix wrapper chains and the immutable std store path where available. Opaque launchers can conceal the underlying executable. Use a direct local binary or a reviewed wrapper. A changed toolchain may include the standard library or linker. No conclusion about a compiler phase follows. Missing or rejected commands leave incomplete evidence. Inspect failure.json and build.json where present. Repeated explicit compiler rejection differs from a timeout. A changed revision, target, input, platform or policy needs a new controlled baseline.

Read cases individually. A behavioral_regression_candidate means the previously matching target now disagrees with a conforming source. Check repeat for reproduced or intermittent, then compare both diffs. Persistent failures remain failures. A contract_conflict means both agreed on an independently wrong result. Possible corrections and separate violations require review. Record the decision, reason and original difference before accepting a divergence. There is no command that turns a waiver into parity.

Inspect source/CASE and target/CASE. For top.ORDER tie permutations, reduction.json records deletion and simplification attempts and hashes. Read reduced.txt alongside original.txt. Two fresh executions must reproduce the property and failing side. Reduction may need a matching local rustc even with frozen captures. It is bounded to 64 trial inputs and makes no minimality claim. Other cases keep the original witness at source/CASE/stdin. Imported commands and unfamiliar code are never run for reduction.

## Offline evidence and scope

```sh
rewrite-in-blood compatibility validate
rewrite-in-blood compatibility list
rewrite-in-blood compatibility search ordering
rewrite-in-blood compatibility matrix --from rust --run first --run second
rewrite-in-blood compatibility show top.ORDER --run first
rewrite-in-blood assess WORKSPACE --capability top.ORDER --requirement 'Unicode collation' --observation first
```

Only pass observed directories you want included. Without runs the records are documented leads. Negative targets are excluded from ordinary support. Conflicts remain visible. Freshness applies to the recorded identity. ASCII ordering cannot establish Unicode collation. A registry lead adds an investigation to the assessment. Keep the original caller until the actual requirement is observed locally.

Use `report RUN` to reread an intact run and `verify RUN` to gate it, even with an empty PATH. Version 2 reports print to stdout. Version 1 workspace reports keep their existing file behavior. Code 3 means blocked execution, 4 means disagreement and 5 includes invalid or stale evidence. The negative-control command succeeds when it demonstrates the expected behavioral fault. Verification of that run still exits 4. Regression reports describe changes. Use verify for the acceptance gate. Never execute argument arrays copied from untrusted data.

Use trusted, fresh output parents outside source directories. Work directories and process groups are operational controls, not security sandboxes. Run trusted compilers only. Keep raw evidence private. See [schema notes](protocol.md).

## BW-006

```sh
rewrite-in-blood export bloodwork old --output public
rewrite-in-blood eval validate public
rewrite-in-blood eval prepare top --condition migration --output task
rewrite-in-blood eval dry-run top
```

Control receives the shared task, original, license, adapter and public examples. Upstream adds pinned official material. Migration adds only the standalone migration guide. Combined includes both. Condition IDs are lowercase. Inspect manifest.json for exact hashes. Only mount agent/ in a clean external environment with identical compiler access, budget and limits. Keep the parent, CLI, checkout and sibling arms inaccessible. Disable global instructions and networking separately. Preparation alone cannot enforce these controls or guarantee unseen cases. No model ran. The dry run simulates correct and faulty observations with identical completion claims. Unknown costs, usage and model details stay null.

The [sample](bw006/bw006.json) is a file proposal. The sibling schema 1 evaluation format describes agent trials. The version 2 donor summary describes observed properties and keeps measurements separate. No live importer has been tested.

## Agent starts

> Assess compatibility only. Read rib-assess and compare top.ORDER in my saved run with the caller's Unicode ordering requirement. Give the exact verified domain, version, fallback and one missing test. Leave code untouched.

> Read rib-verify. Recheck my saved baseline with the supplied absolute local Blood path in a fresh directory. Preserve target code. Report changed cases, original and candidate observations, retry result and reduced witness if available. Stop on missing controls.

## Troubleshooting

If Blood reports that its cache is inside a checkout, keep the failed run. This occurred intermittently under shared /tmp during concurrent builds on 0.0.23. Use a private temporary root outside any checkout, for example `TMPDIR=$(mktemp -d) make donor-integration`, and rerun separately. An infrastructure retry does not repair a semantic regression. A failed check and a passing retry leave the original observation intermittent. If the compiler is missing, list capabilities and replay saved reports until a trusted local compiler is available. Do not change an expected result to bypass a failure.

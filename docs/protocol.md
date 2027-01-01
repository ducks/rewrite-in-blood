# Workspace and evidence protocol v1

## Scope and decisions

migration.json holds a private canonical source directory, explicit language and intent, unknown VCS revision, CLI version, upstream revision and catalog digest. Keep it local. The digest covers ordered relative asset names and SHA-256 identities. Use the same binary to resume. Run validate with the workspace path to check its local copies and records. Regenerate a separate workspace after an asset upgrade and review migrations manually. Keep old captures. ARF lives in an ordinary .arf directory. Use a modern `arf --project . check` for structure. Draft files must fail `--ready`. The [filled order spec](order/.arf/specs/migration.arf) illustrates this distinction. Never initialize a branch.

init reads path metadata only. Source and workspace must remain separate, with stable directories and a trusted parent. Exclusive Linux rename publishes a completed temporary tree. A hard interruption can leave an unpublished .rib-* directory. Review ownership before removing anything. Do not allow concurrent writers or untrusted mount changes.

For a first pass assess reads explicitly repeated --file paths, or a small fixed list of conventional entry points and manifests. Use --review instead to supply a **reviewed** JSON document like examples/extract/review.json. Supply goal, benefit, files and feature rows. Each row contains ID, observable responsibility, source filename, candidate equivalent, status, evidence reference, uncertainty, fallback and impact, in that order. The agent owns these judgments. The CLI stores file sizes and SHA-256 digests in inventory.json, judgments separately in compatibility.json. Dynamic imports remain unknown. Only declared regular files count, at most 128 of up to 1 MiB each, sorted by relative path for identity. Exclude secrets, caches, Git internals and unrelated components. Include every relevant source, configuration and generated input explicitly. Dirty files and non-Git sources work identically. Newly added undeclared files require review.

A critical incompatible feature forces retain. A supported slice (verified or documented_only) with an outside retained boundary and no unresolved critical requirement suggests extract. A verified slice with no outstanding blockers can proceed. Otherwise investigate. Mark untested candidates unknown. Treat documented_only as a spike until exercised. Record FFI, WASM, UI and deployment constraints, rollback, and evidence that would change the decision. A decision is useful even when the source stays in service.

## Import from a trusted project

Operate in the generated directory. Keep original and target builds in separate disposable copies. Read manifests and scripts before any execution. Use a restricted VM or container without secrets, writable host mounts or networking for unknown code. Temporary paths and timeouts alone cannot contain hostile code. Never evaluate a command in a report, application or JSON file.

1. Declare stable case IDs and property IDs in artifacts/contracts.json as in solutions/rust-lease/contracts.json. Write artifacts/contract.md with caller, domain, failures, side effects, exclusions, acceptance and rollback. Save raw inputs as fixtures/ID. IDs allow ASCII letters, digits, dash and underscore, 1 through 80 characters. Limit to 128 cases. Record seeds for generated inputs. Separate hand-authored expectations in artifacts/decisions.md. They cannot replace observations.
2. Choose a fresh run ID such as trial1. Create captures/trial1/tools.json like the following. Record actual versions and argument arrays. For the baseline only runtime, source and environment are needed. Remove secrets before capture.

```json
{
  "schema_version": 1,
  "runtime": "Python 3.14.10",
  "source": ["python3", "-B", "main.py"],
  "target": ["./app"],
  "blood": "blood 0.0.23 (#1b505c10, store vintage #ce5d0f30)",
  "environment": {"LC_ALL":"C"}
}
```

Use the exact output of `blood --version` from the build. The Linux x86_64 release archive pinned in nix/blood.nix reports `#304e45c1` before packaging and `#1b505c10` after Nix changes the ELF loader path. Blood hashes the executable image. Schema 1 capture import, doctor and example runs recognize both complete version strings via src/compiler-images.toml. A matching version number or store vintage alone is insufficient. Changing even one supported label to the other after sealing invalidates verification. Other studies with their own compiler pins retain them.

3. For each case save captures/trial1/source/ID/{stdin,stdout,stderr,exit.json}. Use separate raw files including empty streams. The following is a manual example for the reviewed Python exercise. Set ORIGINAL to the disposable source copy before starting. Repeat for each ID. Only use the exit record shown after a normal exit. Record signals, truncation, timeout or launch failure separately. Do not infer status from a shell pipeline.

```sh
id=tie
d=captures/trial1/source/$id
mkdir -p "$d"
cp "fixtures/$id" "$d/stdin"
status=0
(cd "$ORIGINAL" && LC_ALL=C python3 -B main.py) <"$d/stdin" >"$d/stdout" 2>"$d/stderr" || status=$?
printf '{"schema_version":1,"termination":"exit","code":%s}\n' "$status" >"$d/exit.json"
```

4. Run `rewrite-in-blood baseline . --run trial1`. Review actual outputs, surprises and conflicts. Preserve the baseline. Write artifacts/plan.md naming caller, prerequisites, acceptance (`rewrite-in-blood verify .`) and how to roll back. For plan-only stop here. For a port, write Blood under blood/ and keep caches, build products and stores outside it. Use the pinned guidance. Run blood test during edits, then blood check, blood lint and blood build -o app in the disposable package. A passing test can miss main.
5. Run the compiled app on the same bytes in isolation and save the corresponding target/ID tree. Fill in actual tools.json values. Run `rewrite-in-blood import . --run trial1`, then `rewrite-in-blood verify .` and `rewrite-in-blood report .`. Import preserves a mismatch. Verify returns 4 for a valid disagreement. Each subsequent import needs a new run ID. Copy the frozen source captures and invocation metadata into the new tree. Never regenerate expectations from a candidate.
6. Minimize without deleting the original input. Preserve the property and failure channel as records are removed. Save a distinct case for a different category. Compare the focused repair first and repeat the suite. Keep approvals for intentional deviations in decisions.md. Version 1 conservatively keeps those mismatches red. No automatic waiver. For new baselines rerun the baseline command and keep associated captures and archived records.

## Interpreting the ledger

The [schemas](../schemas/) describe populated records. Draft placeholders use schema_version 1 and draft true. The Rust loaders additionally validate IDs, references and digests by rebuilding comparisons. Cases inherit slice, source and target manifests, tool versions, invocation arrays, policy and contract hashes from their enclosing evidence record. Paths are relative to the workspace. Case SHA-256 covers the entire fixture and both identical stdin copies. The target identity covers all regular files in blood/. A terminal record needs termination exit and integer code 0..255. signaled, truncated, timeout, failed-to-launch and unsupported are incomplete even on both sides. Retain their raw files. No empty suite passes.

Compare exactly by default, including stderr, status and final newline. Only stdout can opt into lf (UTF-8 CRLF to LF), json (parse both, canonical object keys, preserve array order) or line-set (unordered unique UTF-8 LF records). Use exact for ordering, multiplicity, binary data and large numeric representations. The ledger preserves raw streams and first normalization differences. A bad normalizer or invalid JSON fails validation. No file-effect comparator is provided. Required file effects must stay outside this slice or be separately reviewed before any readiness claim.

verify compares saved observations against the declared identities. Toolchain drift means changed recorded tools.json or pin. Use doctor before fresh execution to compare the live environment. verify never probes ambient tools. --history rechecks saved bytes against the archived target identity without authenticating the old binary. Digests detect drift, not authorship. Supplied captures and tool labels are assertions. Review provenance independently. Test harness simulations carry no compatibility weight. Keep migration.json and private diagnostics local. Before sharing, audit relative paths, free text and raw data for sensitive contents. Export sanitized artifacts, captures, contracts, fixtures and pin together with selected context identities.

## Commands and trust

--json on either side of a command emits one schema_version, kind, data envelope. Errors go to stderr with data.code and data.message. Exit 0 includes retain, 2 indicates command syntax or unsupported selection, 3 a blocked tool prerequisite, 4 a verified mismatch and 5 a filesystem, validation, stale evidence or infrastructure error. Use status or next to inspect gaps without failing a script for an incomplete plan.

Discovery uses a separate discovery.json parameter contract. Only explicit --source and --target arguments authorize launching trusted adapters. No artifact supplies a command. See the README for limits, replay and reduction. Doctor probes fixed tool names and example run executes reviewed embedded code. Tool resolution trusts installed absolute system, Nix and user Cargo/Rustup locations on PATH. Exclude untrusted tool installations. Child processes get argument arrays, minimal environment, finite file stdin, separate 64 KiB retained streams, process groups and time limits (5 seconds per case or probe, 120 per build). The runner stops ordinary descendants. It is not an adversarial sandbox. Never pass unreviewed executables to discovery. Offline verify never launches an adapter.

## Donor schema 2

The JSON CLI envelope remains version 1. The [donor workflow](donors.md) uses a separate run.json with identity, timestamps, compiler, runtime, source mode, checks, reproduction arguments, artifacts, cases and properties. Each case references source/ID and target/ID with the original stdin, stdout, stderr and version 1 exit.json format. Declared files are under files/ with SHA-256 or null for absence. A file with zero bytes differs from an absent file. All donor comparison is exact. Null differences mean equality on that comparison only.

The run.sha256 seal covers compact sorted-key JSON. Recompute all rows and validate referenced bytes against the embedded identity before using a claim. A digest cannot authenticate the producer. Missing or corrupt data blocks verification. Raw paths, compiler diagnostics and reductions are local. The earlier version 1 workspace reader also recognizes the previous released catalog without upgrading the workspace.

The BW-006 proposal uses schema_version 2, study, specimen, revision, cases_sha256, compiler_sha256, target_sha256, negative, scope, properties and null measurement fields. `eval validate DIRECTORY` checks exact keys, digests, pinned identities, property names and allowed verdicts against the built-in serializer. See the [generated sample](bw006/bw006.json). A valid public record is a summary and cannot substitute for raw evidence.

## Crossmatching schema 3

[Crossmatching](crossmatching.md) stores analysis.json with schema_version 3, CLI, parser policy, model and SHA-256 digest over the compact serialized model. The CLI envelope stays at 1. The file inventory, symbols, import maps, groups and requirements are canonical. Candidate lists, witnesses and reports are derived. local.json holds only a local root mapping and schema version. A plan keeps the selected facts in artifacts/selection.json and the source identity in artifacts/analysis-scope.json. A stale scan cannot initialize a fresh plan. Preserve old captures separately. No snapshot authenticates an author.

## Universal Donor

The [lease pilot](bridge.md) reads a schema 1 Crossmatching selection and scope alongside the draft, without upgrading it. The adjacent schema 1 boundary.json records the manual review and identity of the selected plan. The sibling verification directory holds verification.json and captures/{source,target}/ID with the same stdin, stdout, stderr and exit.json layout. Source records encode direct return values. Invalid wire requests target only the decoder. The independently retained digest of verification.json binds all observed stream digests. Offline replay recomputes the rows, while local selection also requires current bindings and the explicit executable. A report never grants permission to execute. Demo traces are local observations and carry no selection authority.

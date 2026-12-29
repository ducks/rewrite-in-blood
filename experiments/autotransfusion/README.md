# Autotransfusion

G0 selected its own donor verdict helper. A Rust caller shadowed a compiled Blood mutation and caught a false acceptance of two matching wrong answers. The fixed implementation took all eight decisions with zero direct calls. Rollback made zero launches. G1 then prepared a real migration workspace and evaluated new evidence. G2 came from the same Rust input and a fresh Blood source file. It also handled a three-function Rust fixture with a value comparison, a write and an unresolved callback. The chain ends here.

**Shared-context second port.** Codex authored both packages in one conversation. G0 and G1 supplied guidance, plans and decisions. The pinned Blood compiler built the executables. No autonomous translator, self-hosting compiler or independent author trial was demonstrated.

## Run it

Use the repository root, Linux x86_64, Python 3.11+, GNU Make, Cargo with the locked crates already cached and the exact compiler in upstream/blood.lock.toml. On NixOS use the pinned `nix develop --offline .#full` shell, with Bubblewrap and coreutils on PATH and user namespaces enabled. The shell requires the full closure locally. A missing tool, failed namespace or wrong compiler blocks the live path. There is no installer. No daemon, credentials or hosted models are needed.

```sh
make auto-plan                 # Original scope, no execution
make auto-test                 # Portable evaluator controls
make auto-demo                 # Recorded replay
run=$(mktemp -d)
make auto-integration RUN="$run" G2_SOURCE="$PWD/dist/autotransfusion/g2"
make auto-report RUN="$run"
```

This strict command rebuilds previously authored source. The local G2 result is separate and ignored. A checkout without it must use the staged handoff. Always use a new private root outside the repository and provide only trusted source packages and executables. The staged equivalent follows.

```sh
run=$(mktemp -d)
make auto-freeze RUN="$run"
make auto-baseline RUN="$run"
make auto-build-g1 RUN="$run"
make auto-gate RUN="$run"
make auto-prepare-g2 RUN="$run"
cat "$run/B/clean room/G2-HANDOFF.md"
```

Give a new author only a **copy** of B/clean room, a fresh home and cache and the pinned compiler. Preserve the original directory. Start with `./rib --json next work`. The [public contract](contract.md), [skill](skills/rib-autotransfusion/SKILL.md) and [sample handoff](handoffs/G2-HANDOFF.md) explain the return format. Keep the evaluator, Rust migration executable, previous solutions, results and Git history inaccessible. Check isolation independently. A directory copy alone cannot enforce that.

```sh
make auto-build-g2 RUN="$run" G2_SOURCE="/absolute/path/to/returned/result"
make auto-compare RUN="$run"
make auto-report RUN="$run"
```

The live gate uses the packaged CLI outside the checkout from a working directory with spaces. To reproduce a single invocation copy the installed rib and bundle.json together. The program looks for the public bundle in its current directory. For example, after a full local run use the following.

```sh
room=$(mktemp -d)
cp "$run/G1/rib" "$run/G1/bundle.json" "$room"
(cd "$room" && PATH='' ./rib --json context rib-port --with rib-bridge)
```

## What the comparison measures

[Scope](scope.json) fixed the denominator before G1. The [inventory](recorded/coverage.json) records options for all 30 command families and their subcommands. Eleven have bounded native subsets. The seven recursive checks are initialization, selective context, a work order, a missing observation, a disagreement, a repair and stale evidence. The [case matrix](recorded/summary.json) compares 27 checks. Four were randomly selected public skill bodies after authoring. They test fresh selection and byte preservation. No private holdout claim is justified. The broad family count and the case denominator measure different things.

- G0 used analyze, explain and plan on src with candidate donor::run::verdict. Crossmatching reported partial coverage, no direct effects, three retained callers and no numerical difficulty estimate. The manual prediction was a direct port for the decision and a representation change for workspace I/O. The eight classifications did port directly. The actual verification route revealed a larger gap. Its saved comparison checked parity even when both answers were wrong. The donor classifier cannot enforce independent correctness unless a caller supplies the two correctness judgments. The regression case is common-wrong. No change to the frozen analyzer was justified.
- G1 uses recursive prerequisite traversal. G2 uses a pending stack. Both execute their own classification, SHA-256 source checks, exact comparison and resume logic. catalog Markdown, guides and ARF drafts come from the frozen public resources. Planning is a lexical check of a unique function and obvious local effects. Neither candidate implements tree-sitter, dependency closure, callback resolution, Cargo orchestration, the registry or the complete capture ledger. The external Python harness prepares resources, records observations and calculates the independent comparison. Neither Blood executable invokes Rust.
- G0 reads actual version 1 captures through baseline, import, verify and next. External setup supplies a reviewed assessment and a one-case contract. The Blood ports use the documented single-case projection with an independent expected observation. A common wrong response yields review from G0 and conflict from G1 and G2. Diagnostics for an invalid flag and the help text also differ. These differences remain visible. A pass on an envelope or exit code does not imply full textual equivalence. Missing features never count as passes.
- The CLI comparison preserves array order and stream separation. The evaluator retains raw captures and exit records, compares envelope objects, substitutes the temporary creation root and checks resource side effects separately. Resume actions are mapped to baseline, repair, review, conflict, incomplete and stale. The extra gate checks include policy and target changes, cycles, missing dependencies, stale selection, empty evidence, missing captures and a nonzero status. The mutation that omits skill text compiles successfully. The second mutation accepts a contract conflict. Both are confined to tests.
- Public scope is limited to trusted UTF-8 files, one source list and one capture per workspace. Names and layouts are constrained. Directories require a trusted single writer. No atomic publication guarantee for Blood workspaces. Selection uses heuristics and can miss indirect effects. Treat classifications as draft advice. Keep all real writes and cutover authority in the existing application.

## Provenance and isolation

The first freeze captured commit 33a7415 plus the local Universal Donor changes. [allow.json](allow.json) pins each input. Later reproductions extract the exact pre-experiment prefixes of four append-only files and verify every byte against that manifest. Any other drift stops the run. Keep the original snapshot if upgrading those files. G0 builds offline and runs locked tests. Both authoring roots receive the same sorted src/**/*.rs bytes, including Rust test references. Their digest excludes files.txt. G0 embeds existing public Blood examples for ordinary commands. The authoring materializer supplies none of the example or port sources. Public guidance can still mention Blood syntax and experiments.

The guide runs under Bubblewrap with a read-only source, its explicit ELF binary, loader and libc, no project PATH, private home and no network. The harness rejects links and checks source bytes, extra writes and excluded sentinel visibility. The authoring session and trusted compiler remain outside that runtime sandbox. The first B contained the real generated work order and context. The clean-session distribution additionally includes the written public protocol and agent skill. Neither includes G1 implementation files. For the signature check G1 consumed supplied observations from a compiled fault and a fresh G2 execution. G2 passed the same gate and a tiny independent fixture with no prior CLI available inside its namespace.

The [origin and build log](recorded/provenance.json) separates compile attempts from authoring cost. One early scan reached a 1 MiB file limit. The bounded evaluator now allows 8 MiB per file, 8 CPU seconds and a 15 second timeout for invocations. It accepts only regular files, checks output counts and preserves each run. Compiler steps have separate timeouts. The filesystem limits are per file and the reviewed toolchain remains trusted. Use a quota for hostile workloads. Source acquisition, authoring time, tokens and costs were not independently measured.

G0/reference holds the command inventory, initial captures and prediction. See pilot.json, gate1, B/inputs.json, gate2, smoke, review, oracle and comparisons for the stages. A supplied package can reproduce a build, never independent authorship. [Recorded evidence](recorded) is the sanitized export for slug autotransfusion. No accession was assigned. BPM was absent from PATH. No downstream project was used or updated. Keep Rust as the release binary and rollback route.

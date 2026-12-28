# Crossmatching

## First experiment

On x86_64 NixOS use `nix develop` and `make crossmatch-demo`. After provisioning the locked dependencies, static use works offline with the installed CLI alone. For native Rust and Blood tests use `nix develop .#full -c make crossmatch-integration`. A missing runtime blocks that test. No Graphviz installation is needed.

```sh
export PATH="$PWD/target/debug:$PATH"
work=$(mktemp -d)
cp -r examples/rust-dispatch "$work/orders"
rewrite-in-blood analyze "$work/orders" --goal pilot --output "$work/before"
rewrite-in-blood candidates "$work/before" --limit 3
rewrite-in-blood explain "$work/before" rules::dispatch
rewrite-in-blood graph "$work/before" --focus stamp --format dot
rewrite-in-blood plan "$work/before" --candidate rules::dispatch --output "$work/port"
rewrite-in-blood next "$work/port"
sed -i 's/if a <=/let _ = super::stamp(); if a <=/' "$work/orders/rules.rs"
rewrite-in-blood analyze "$work/orders" --goal pilot --output "$work/after"
rewrite-in-blood impact "$work/before" "$work/after"
rewrite-in-blood next "$work/port"
```

The edit brings a clock into the dispatch closure through stamp and timestamp. The old plan now needs a rescan. Keep the original caller in service. Moving the clock read into the caller and passing time as data is a proposed change requiring its own baseline.

Query the same JSON in Nushell with the actual scan path substituted for SCAN.

```nu
rewrite-in-blood candidates SCAN --json | from json | get data.candidates | select id decision unknown
```

The trusted example command `rewrite-in-blood example run rust-dispatch --output NEW` builds its own selected plan from the embedded Rust sources, records the original, tests a bad comparator, repairs and verifies it. On input `2 2`, Rust emitted AB and the mutant BA. Both exited 0. The repaired run matched all four cases. Keep the audit clock in Rust. This two-number grammar has no removable third order. For the supported line reducer run `rewrite-in-blood corpus dispatch --output FIFO` separately. Use `verify NEW --history negative` for saved failure evidence and `verify NEW` for offline replay. No project discovered by analyze gets executed.

## Scope and interpretation

Use `--component crates/worker` for a subtree and `--configuration LABEL` to record the intended platform or feature assumptions. This label does not expand build conditions. Choose an exact ID from candidates or analysis.json. Use `--explore` to include private and otherwise unused functions. Preserve warnings when selecting a lower-ranked boundary.

- `--goal pilot` asks for cheap characterization and rollback. It makes no throughput prediction.
- `--goal replace-dependency --dependency std` identifies matching operations and their callers. Imports are separate leads. Unresolved references, build alternatives and retained operations prevent any removal guarantee.
- `--goal preserve-behavior --operation stamp` focuses on one operation. Review input and error types, ownership, callbacks, state, ordering, serialization, cleanup and environment with its callers.

The canonical analysis.json contains file hashes, paths, manifest summaries, symbols, import maps, typed references, dependency groups and annotations. Keep local.json private. Share only reviewed summaries. Names, type signatures and user-supplied rationales may be sensitive. Stable digests omit the local root and timestamps. Comments and line shifts can change the source digest even when the logical graph is unchanged.

Discovery uses sorted breadth-first traversal. Defaults are 512 supported files, 4 MiB total, 8192 edges and depth 24. Use --max-files, --max-bytes, --max-edges and --max-depth to narrow them. Additional caps include 1 MiB per file, 20000 directory entries, 3000 symbols, syntax depth 128 and 256 symbols during dependency expansion. Read both excluded and coverage_gaps. Generated, vendored, VCS and build trees are skipped. A gap can affect every recommendation. Never infer absence of dependencies from a partial scan.

## Parser decision and support

Tree-sitter 0.25.10 and pinned Rust 0.24.0, Python 0.25.0 and Go 0.25.0 grammars compile into the binary. A shared tree and source-span interface keeps the scan independent of language runtimes. Syn offers richer Rust-specific syntax but would require a second traversal model. No type checker, macro expansion, build scripts, imports or plugins run.

| Language | Extracted | Review manually |
|---|---|---|
| Rust | Cargo members and dependency keys, path and inline modules, functions, types, impl methods, explicit imports and aliases, direct calls, visibility and tests | Traits, macros, glob and nested imports, cfg variants, re-exports, closures and method dispatch |
| Python | Path-based modules, functions, classes, simple imports and aliases, direct calls and test references | Import-time effects, decorators, dynamic imports, monkey-patching, object calls, relative imports and nested scopes |
| Go | go.mod identity, directory packages, exported functions, named receivers, imports and qualified calls, tests | Interfaces, function values, generated files, build tags, init, goroutines and nonstandard import paths |

Exact edges are justified by the supported syntactic model. Other bindings may be possible or unresolved. The scanner conservatively tracks simple parameter and local shadowing. Arbitrary lexical rewrites and build-specific resolution remain open. Duplicate identities are ambiguous. Paths and line spans are evidence locations. A rename changes identity. Classifying an operation requires a qualified catalog match. A local open does not establish filesystem use.

Edges point from callers to callees. Imports, type references and test references are distinct from executed calls. Strongly connected call groups stay together. The focused graph includes relevant callers and deterministic shortest effect witnesses. Breadth-first propagation follows exact edges only. Unknown calls stay on the investigation list. No observed effect in scope establishes no purity guarantee.

The pilot compares eligibility first. Retain observed service boundaries, investigate unknowns, then prefer caller-backed candidates with fewer unknowns and effects, a smaller closure, simpler signatures, applicable observations and test references. Stable IDs break ties. Equivalent closures coalesce. Test references alone provide no execution evidence. Selecting a module uses `module:NAME`. The ARF draft orders dependency groups first. Inspect artifacts/selection.json and artifacts/plan.md. Use impact on two analysis directories or two generated plans. Plan differences do not indicate execution differences.

## Caller evidence

Pass `--run RUN` for each saved donor observation. Identical extracted source gets property leads. Explicit requirements can change eligibility. Consult `compatibility show top.ORDER --run RUN` and supply `--annotations FILE` outside the source. Each note needs a symbol ID, the declaring file SHA-256 from model.files and a reason. Examples of optional fields follow.

```json
{
  "schema_version": 1,
  "annotations": [{
    "id": "stamp",
    "sha256": "replace with the main.rs digest",
    "reason": "Audit timestamps belong to the host",
    "entry": true,
    "retain": "host clock",
    "invariant": "one audit time per report",
    "dynamic_target": "operator-reviewed callback"
  }]
}
```

A note can also specify a require object with capability, operation, domain, revision, policy (exact), platform, version and compiler (binary SHA-256). Only copy a domain after checking it against the caller. Missing, conflicting or stale observations leave the question open. A dynamic target note does not change a machine edge. No annotation can create a passing test. The integration test compares two similar functions. Only the caller requiring the exact observed ASCII property becomes ready to characterize. A Unicode requirement stays unresolved.

## Checks and limits

Golden counts cover labeled direct call sites only, including line numbers. The final column counts unresolved call sites separately.

| Fixture | Expected | Found exact | Missed | Incorrect | Unresolved |
|---|---:|---:|---:|---:|---:|
| Rust | 1 | 1 | 0 | 0 | 2 |
| Python | 4 | 4 | 0 | 0 | 1 |
| Go | 4 | 4 | 0 | 0 | 1 |

These counts have no predictive accuracy claim. Static scans of the pinned top, normalized and ranks helpers locate the donor properties but leave method calls and adapter integration under investigation. The toolkit's own src scan found 176 symbols in 16 files in 0.46 seconds on one debug run. The first lead was donor::run::verdict, a boolean reconciliation operation with two observed callers. Start by checking the truth table against shared-fault and correction cases. Glob imports and incomplete resolution justify investigation. No self-port was attempted.

## Agent handoffs

> Assessment only. Read rib-inventory and rib-assess. Analyze this component for a pilot. Compare the top two boundaries, cite caller paths and identify the first missing observation. Keep source unchanged. Recommend retention if no credible experiment exists.

> Plan one slice. Read rib-plan, the selected explanation and matching property records. Create one fresh sibling workspace. Show the draft order and the next missing evidence. Stop before executing project code or changing the target.

# Rewrite in Blood

*Some patients are better left alone.*

Start with a working program and a reason to change it. The CLI creates a private workspace, selects guidance, fingerprints reviewed files and compares saved observations. Your agent reads the program, judges feasibility and writes Blood. Native comparisons execute reviewed embedded examples and donors with hand-authored reference ports. No translation service, deployment, model credentials or global agent setup.

## What should move first?

`make crossmatch-demo` compares a dispatch rule with a shorter wrapper. The wrapper reads the clock through a helper. The dispatch rule takes two timestamps as data, so the caller can replay a tie without controlling wall time.

```sh
make build
export PATH="$PWD/target/debug:$PATH"
work=$(mktemp -d)
rewrite-in-blood analyze examples/rust-dispatch --goal pilot --output "$work/scan"
rewrite-in-blood explain "$work/scan" stamp
rewrite-in-blood plan "$work/scan" --candidate rules::dispatch --output "$work/port"
rewrite-in-blood next "$work/port"
```

Excerpt from the CLI on the teaching fixture

```text
pilot | 3 files, 8 symbols, 0 gaps
rules::dispatch  rules.rs:2  ready to characterize  []  bounded caller operation, no effects observed in analyzed scope
stamp  main.rs:7  retain  ["clock"]  effect crosses the proposed boundary
"clock": [
  "stamp",
  "timestamp",
  "main.rs:6 Clock::now"
]
"next": "characterize baseline and specify artifacts/contracts.json"
```

The [Crossmatching guide](docs/crossmatching.md) covers Rust, Python and Go, a controlled edit, evidence matching and the installed CLI. Static commands work without Blood. Use `make crossmatch-integration` for the fresh native comparison.

## Will my ports survive a compiler upgrade?

`make donor-demo` builds a real repository ranking helper and a Blood port, reverses one tie, reduces the failure and checks the repair. It also runs the Go dispatch example. Both dispatchers deliver **three orders**. The original emits `z a b`, the faulty port emits `a z b`. Equal timestamps must preserve acceptance order. With just `0 z` and `0 a` on separate lines the bug survives. The repaired executable emits `z a`. Giving both sides the wrong history passes parity and fails the independent FIFO check.

Use `nix develop .#full` for the native demos or supply Rust, Go, Python 3, a linker and Blood locally. After `make build` add target/debug to PATH. Keep the first directory for tomorrow.

```sh
rewrite-in-blood corpus run top --output before
rewrite-in-blood recheck --baseline before --toolchain /absolute/path/to/blood --output after
rewrite-in-blood regression report before after
rewrite-in-blood compatibility show top.ORDER --run before --run after
```

For offline replay use `rewrite-in-blood report before`. The CLI embeds all three donors. [Donor guide](docs/donors.md) covers the 35 cases, exact compiler identities, reduced inputs and BW-006 handoff.

## Start without Blood

On x86_64 Linux use stable Rust with Cargo and a linker, or enter `nix develop`. The first dependency fetch needs a cache or network. Once built, the binary embeds its own catalog.

```sh
cargo build --locked
export PATH="$PWD/target/debug:$PATH"
rewrite-in-blood doctor
rewrite-in-blood validate
rewrite-in-blood tree
rewrite-in-blood show rib-assess
rewrite-in-blood guide python
rewrite-in-blood context rib-port --from python --with rib-services
work=$(mktemp -d)
rewrite-in-blood init --source ./examples/python-order --from python --output "$work/desk"
rewrite-in-blood assess "$work/desk" --file main.py --file test_order.py
rewrite-in-blood next "$work/desk"
```

For project-local discovery run `rewrite-in-blood install "$work/desk"`. Use `--agent codex`, `--agent claude` or `--agent claux` to select one. Codex and Claude Code get local skill entries in .agents/skills and .claude/skills. Claux reads CLAUDE.md in trusted projects. All entries point to the workspace workflow. Repeating installation preserves matching files and refuses conflicting instructions. No home directory changes.

Open the new directory in Claux, Codex, Claude Code or a Markdown-capable agent. Start with AGENTS.md. For a blind exercise give the agent the source directory and the [batch contract](solutions/python-order/contract.md) only. Keep solutions/ and the reference run out of its context. On reopening, run `rewrite-in-blood next .` there. The earliest missing evidence controls the next step. Without a reviewed feature map the recommendation is investigate.

For real work substitute an external source and choose `--intent assessment-only`, `plan-only` or the default `port-one-slice`. Require a new output under an existing trusted parent. Use `--from rust`, `python` or `go` for the selected component. Stop if the only useful feature needs an unavailable backend, the owner cannot permit rollback or a platform requirement cannot be demonstrated. See the [stop review](docs/milestone-0.md). Try both synthetic judgments with `make demo`.

## Five-minute Order Desk repair

![Order Desk replay. Alphabetical ties fail FIRST at stdout byte 2. Restoring insertion order passes 9 of 9 cases.](docs/order-desk.gif)

[Terminal transcript](docs/order-desk.cast) · [Recorder](scripts/record-demo.py). The replay condenses JSON from a fresh run. GIF timing is adjusted for readability. Regenerate with Python, Pillow, Noto Sans Mono and the pinned compiler using `python3 scripts/record-demo.py target/release/rewrite-in-blood`.

Use the pinned compiler and Python 3. The easiest setup from the repository is `nix develop .#full`, then repeat the Cargo build and PATH export above. With dependencies cached the exercises run offline. Use a fresh directory for each run.

```sh
work=$(mktemp -d)
rewrite-in-blood example run python-order --output "$work/order"
cd "$work/order"
rewrite-in-blood verify . --history negative  # expected exit 4
rewrite-in-blood verify .
rewrite-in-blood report . --json
rewrite-in-blood next .
```

The runner captures the original once, builds an alphabetical tie-break, checks that FIRST fails, repairs the target and runs the tie first followed by the remaining cases. Read fixtures/tie, then compare captures/negative/{source,target}/tie/stdout. Both exit 0. Byte 2 is `v` versus `c`. The corrected secondary key is the first insertion index. Compare artifacts/history/negative.blood with blood/main.blood. Both versions, the raw failed observations and the successful comparison remain local. Append a comment to the **generated** blood/main.blood and run next again to see stale evidence.

The runner creates a separate private rib-source-* sibling for the immutable source snapshot. Keep it with the workspace. Revalidation reads saved bytes and current files, with no compilation. For a fresh execution repeat example run with another output. For your own implementation follow the [capture protocol](docs/protocol.md).

## Real utility migration

Try the [CPython Base64 filter](ports/cpython-base64/README.md) to compare a native Blood implementation with the installed Python standard library CLI.

## Evidence from the reference runs

Linux x86_64, CLI 0.1.0, Blood 0.0.23 build #1b505c10, store #ce5d0f30. The [pin](upstream/blood.lock.toml) records guidance revision f3fc22cb0beab5bef698feaf274a7d472deb61af. Each run executed a native source test, one Blood test, check, lint, native build and byte comparisons. The table counts one suite per example. The strict gate repeats each suite in a new directory.

| Example and runtime | Broken matches | Repaired matches | Tested properties | First tie difference |
|---|---:|---:|---:|---|
| [python-order](solutions/python-order/contract.md) · Python 3.14.10 | 6/9 | 9/9 | 3 | FIRST byte 2 |
| [rust-lease](solutions/rust-lease/contract.md) · rustc 1.100.1 | 8/11 | 11/11 | 3 | DEADLINE byte 0 |
| [go-dispatch](solutions/go-dispatch/contract.md) · Go 1.27.4 | 6/9 | 9/9 | 4 | SEQUENCE byte 0 |

For Delivery Window, strict less-than emits late at equality. Restore less-than-or-equal after checking generation. For Dispatch Queue, sorting IDs moves a before z. Restore acceptance sequence as secondary key. Keep the original two-order input. The generated burst uses 100 records, timestamp (17 × index) modulo 7, ID from ascending blocks of 26 and descending letters within each block.

```sh
work=$(mktemp -d)
rewrite-in-blood example run rust-lease --output "$work/lease"
rewrite-in-blood example run go-dispatch --output "$work/queue"
```

These samples exclude production integration, file permissions and concurrent callers. No independent agent trial was performed. Blood is pre-alpha. Keep credential handling and unaudited crypto or TLS out of production ports.

See [development and releases](CONTRIBUTING.md), [precedents](docs/precedents.md), [evidence and safety](docs/protocol.md) and [roadmap](ROADMAP.md).

The [saved run summaries](docs/evidence/) include source and target identities, every case decision and the original counterexamples. Use example run to regenerate a workspace with the raw streams. These summaries alone cannot be verified as captures.

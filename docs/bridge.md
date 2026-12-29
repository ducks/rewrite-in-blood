# Universal Donor

The Rust caller owns a queue of seven reports and the delivery sink. It gives Blood four integers. The first two reports complete A at the deadline. Rust emits one delivery. A generation mismatch on B precedes the late check. The next B report is late. A future generation for C is stale, then C finishes early and D finishes at the upper bound. The expected delivery log records event index, order, active generation and completion time.

```json
[[0,"A",0,0],[5,"C",1,0],[6,"D",999999,999999]]
```

## Try the pilot

Use a trusted parent outside application sources. On x86_64 NixOS enter `nix develop .#full` with the pinned dependencies cached. The default shell suffices for planning. Use Python 3.11 or newer for the second host. Build with the compiler in upstream/blood.lock.toml. Run one native build at a time and give it a private temporary directory. `make bridge-demo` runs the Rust sequence in one command.

```sh
make release
rib="$PWD/target/release/rewrite-in-blood"
work=$(mktemp -d)
run="$work/run"
"$rib" bridge demo "$run" > "$work/local.json"
python3 tests/bridge/transcript.py "$run"
"$rib" bridge report "$run/broken-verification"
"$rib" bridge run
```

For the following commands retain the repaired receipt printed by your own fresh demo or verify operation independently. The example reads the immediate output of that controlled build. Never derive trust from a downloaded workspace. Choose the executable yourself.

```sh
receipt=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["repaired"]["verification"]["receipt"])' "$work/local.json")
v="$run/repaired-verification"
exe="$run/repaired"
bad="$run/broken"
sha=$(sha256sum "$bad" | cut -d' ' -f1)
"$rib" bridge run --mode shadow --artifact "$bad" --sha256 "$sha"
"$rib" bridge check "$v" "$receipt"
"$rib" bridge run --mode candidate --artifact "$exe" --verification "$v" --receipt "$receipt"
printf '1 1 9 9\n' | "$rib" bridge decide --mode candidate --artifact "$exe" --verification "$v" --receipt "$receipt"
"$rib" bridge rollback
python3 -I "$run/host.py" original
python3 -I "$run/host.py" shadow --artifact "$bad" --sha256 "$sha"
python3 -I "$run/host.py" candidate --artifact "$exe" --rib "$rib" --verification "$v" --receipt "$receipt"
python3 -I "$run/host.py" original
```

The Python host checks the receipt using the explicit local CLI, confirms its own source and suite hashes and makes seven direct preflight calls. It then invokes the executable itself for each report. Missing or malformed results fail closed in candidate mode. Rust additionally supports `--fallback` on verified candidate runs. It calls the direct implementation once on infrastructure failure before any commit. A changed executable fails closed. Stale and late are successful decisions. Shadow waits synchronously, keeps the original result on failure and counts the comparison as uncovered. The delay is in trace.ns, including the identity check.

Selection lasts one invocation. The next `bridge run`, `bridge decide` or `bridge rollback` defaults to original and ignores evidence and executable flags. There is no resident worker or shared configuration. The single-line CLI preserves the [original contract](../solutions/rust-lease/contract.md). Use `--json` for route evidence without the raw input. Exit 2 means invalid input, 3 blocked selection or tool, 4 fresh verification mismatch and 5 runner, capture or fail-closed error. A successful report means the saved result could be reconstructed. Inspect results.supported and current separately.

## Review and reproduction

`bridge plan "$work/plan"` copies only the embedded lease specimen and uses Crossmatching to select decide. The original draft and ARF files live in cross/. Selection says investigate. The manual review in boundary.json narrows eligibility to the comparison on supplied values. Unknown callers remain unknown. Reject delivery, billing, credentials and unresolved callbacks. Extract a pure decision, capture time once and characterize again before considering a shadow. Keep the effectful commit in the caller.

`bridge verify "$work/plan" "$trusted" "$work/attempt"` executes a separately reviewed executable in isolation from caller effects. Keep plan and each new verification side by side. External builds have unknown provenance. Only the demo records the actual compiler, wrappers, source mutation and build command. Evidence binds exact bytes, suite, adapter, caller, platform, protocol, selected plan and scope. Changing these requires fresh evidence. Reports read fixed paths and never launch a program. Earlier workspaces retain their catalog and skills. Existing drafts confer no authority.

The verifier uses the Milestone 2 capture layout and exact stream differences. Direct Rust captures encode the return value in memory with success status. Independent expectations extend DEADLINE, STALE and INVALID with ordered delivery expectations. Check the donor verdict, projected effects and actual demo.json separately. The shared exclusive-deadline control agrees and violates the contract. Swapping the timestamps makes the correct port return on-time for a late report. The first failure is already minimal at four zeroes. The donor reducer handles a different input grammar. Replay it locally with the explicitly selected broken build.

```sh
printf '0 0 0 0\n' | "$rib" --json bridge decide --mode shadow --artifact "$bad" --sha256 "$sha"
"$rib" bridge verify "$run/plan" "$bad" "$run/again"
# Expect exit 4 and a new, preserved record
"$rib" bridge report "$run/again"
```

In Nushell, with the demo path bound to run, inspect the real disagreement rows.

```nu
open ($run | path join demo.json) | get broken.shadow.trace | where outcome == disagreement | select id case rust blood origin ns
```

## Wire and supervision

One compact UTF-8 JSON object per stream, EOF immediately after the closing brace. Exact field order and spelling follow these bytes.

```json
{"v":1,"id":0,"op":"lease","active":0,"reported":0,"deadline":0,"completed":0}
{"v":1,"id":0,"decision":"on-time"}
```

All numbers are canonical unsigned decimal integers up to 999999, including the echoed ID. Only version 1 and operation lease exist. Decisions are stale, on-time or late. No extra fields, duplicates, nulls, escapes, alternate whitespace, debug output or LF. Invalid requests return 2 with empty stdout and invalid plus LF on stderr. Limits are 256 bytes each way and 4096 diagnostic bytes. Compare exact response bytes and exit status. The caller makes a result visible only after validation.

The Unix supervisor supplies stdin through a complete rewound anonymous file. Separate temporary files for stdout and stderr avoid pipe backpressure, partial writes and hangs on inherited descriptors. It checks output lengths, kills the ordinary process group and waits for the child. The 500 ms deadline begins before spawn. Blocking OS operations and final cleanup can overrun it. Memory reads are capped. Temporary disk usage can overshoot before polling. Python checks output sizes after waiting. Only trusted synthetic programs qualify. Process groups cannot contain detached descendants or prevent writes. Hashing a path before launch leaves a substitution race. Protect executable directories, interpreter and dynamic dependencies. No report is a signature or a sandbox. Keep raw demo files private. Use the transcript for sharing.

## Measurements and optional probes

`make bridge-test` runs portable Rust controls. `make bridge-integration` runs the strict installed CLI, both hosts, the experimental caller and smoke timings. Missing Blood fails this gate. `make bridge-report RUN="$run"` replays the repaired captures. `make bridge-bench-smoke` builds a fresh pair and measures 1 and 10 decisions. To include 100 and 1000 run the following after reviewing the budget.

```sh
"$rib" bridge bench "$exe" "$v" "$receipt" --full > "$work/bench.json"
```

Smoke allows 144 child launches and full allows 22,260, excluding builds. Ctrl-C cancels the host. One warmup per configuration precedes five or nine trials in alternating order. Measurements inside the Rust process include per-use hashing, serialization, child execution, response checks and recording effects. They exclude application startup, selection, fixture construction and compilation. Compare identical visible hashes. Raw trials retain errors. The maximum is the observed tail for these small samples. No per-trial memory measurement. The batch experiment sends up to 1000 ordered canonical frames joined by LF in one bounded request, then checks every LF-terminated result. It uses a separate build with no selection authority.

`make bridge-probe` uses the installed compiler, rustc, native linker, nm, ldd, wasm-ld and Node. Read the printed directory's probe.json for exact argv, diagnostics and per-direction outcomes. Sources are in tests/bridge. The Linux cdylib exposes four uint32_t arguments and one uint32_t result. Zero means invalid, then 1 stale, 2 on-time and 3 late. Check the generated header, symbol, registration and same-thread trap code. No shared buffers. Native crashes terminate the disposable caller. The reverse probe links a Rust static archive with panic abort. WebAssembly uses a callable export, no imports and a constructor if present. The host process is time bounded. None of these adapters load on normal startup.

## Agent handoffs

- **Assessment** — Read the saved selection, scope and plan offline. Trace ownership of time and effects. Name one rejected operation and one unknown. Stop before executing code.
- **Pilot** — Use the pinned local compiler and embedded synthetic inputs. Run make bridge-integration. Return both artifact identities, the effect log, independent counters and rollback evidence. Stop before any real cutover.
- **Mismatch** — Preserve the old verification. Inspect the failing property with bridge report. Compare the wire snapshot, decision and delivery separately. Obtain a reviewed binding for any fresh run. Use a new output and retain the original route.

## Local decision memo

[Redacted observations](evidence/bridge.json) cover Linux x86_64, Blood 0.0.23 (#1b505c10, store vintage #ce5d0f30), rustc 1.100.1, GNU ld 2.47 on PATH, wasm-ld 23.1.5 and Node 24.14.1. The shared object, reverse static link and Wasm export all passed seven valid cases plus one range rejection. The first reverse link lacked the archive after a Rust edition error. Compiling the archive with edition 2024 resolved it. The subprocess executable used glibc and the Nix ELF interpreter. An empty PATH worked with those dependencies present. The legacy ARF installation lacked check.

The first isolated live gate passed. A concurrent rerun encountered a compiler cache refusal under /tmp. A private temporary directory and serial native tests passed. Other local builds overlapped parts of the full benchmark. Use these timings as observations under changing load. Each cell below is median / maximum milliseconds for nine trials after warmup. All 22,260 launches completed without a failed trial.

| Reports | Direct Rust | Shadow | Candidate | Experimental batch |
|---:|---:|---:|---:|---:|
| 1 | 0.000219 / 0.000497 | 7.06 / 11.30 | 6.74 / 13.35 | 6.61 / 16.90 |
| 10 | 0.00193 / 0.00288 | 62.43 / 81.48 | 62.71 / 76.25 | 5.11 / 16.02 |
| 100 | 0.00864 / 0.0138 | 262.02 / 647.54 | 259.90 / 894.12 | 2.36 / 11.98 |
| 1000 | 0.113 / 0.149 | 2346.10 / 6964.68 | 2474.95 / 4263.13 | 3.96 / 6.46 |

**Lease.** Keep the direct Rust call. The pilot proved reversible selection, with three broken ties detected and seven repaired decisions plus fifteen bad requests verified. Ordered deliveries matched and rollback made zero launches. Batching substantially reduced overhead but entails a distinct protocol, different latency and new verification. The fixture supplies no operational justification for a cutover.

**Autotransfusion.** Run `rewrite-in-blood bridge experiment` for the real donor::run::verdict helper. The tool's self-scan flagged partial coverage. The experimental caller consumed all eight three-bit classifications and accepted only 111. Keep this helper in Rust. No helper-specific benchmark or rollback was performed. Trace each reachable combination through real evidence consumers, independently classify contradictory records and measure the end-to-end cost before attempting Milestone 5.

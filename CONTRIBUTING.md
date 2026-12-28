# Local development

Use stable Rust (edition 2024) and Linux. make help lists targets. make setup fetches locked Cargo dependencies explicitly. Run make ci for fmt, check, Clippy, catalog and compiler-free tests. Run make verify-examples for the strict native gate with Python 3, go, rustc, cc and compatible Blood. A missing tool fails the gate. CI labels portable and automatic full jobs separately. Both run on disposable GitHub-hosted Linux runners with read-only repository access. The full job exercises the Nix package on pushes and pull requests.

## Toolchain

```sh
nix develop
nix build
nix run . -- tree
nix flake check
nix develop .#full -c make verify-examples
```

The default flake package uses Cargo.lock and x86_64-linux nixpkgs. No Blood bootstrap for the CLI. The optional full shell uses the release binary and matching source archive from nix/blood.nix, patches Linux ELF dependencies and builds a read-only std store. Nix may fetch dependencies during provisioning. Use --offline with populated caches. A missing system loader on NixOS can look like a missing binary. Use the wrapped compiler with clang rather than running the raw ELF. On other Linux installations, use a trusted pinned release in a system tool directory with its corresponding standard library and native linker. Run doctor. If a runtime is absent, enter the full shell or install it explicitly. For a mismatched compiler keep planning offline until the expected build is available. No command updates the compiler. The optional modern arf validator must provide check. An old arf can be ignored.

The compiler searches package.blood and enclosing workspace.blood for configuration and can switch toolchains. The runner forces BLOOD_TOOLCHAIN=local, BLOOD_TOOLCHAIN_AUTO=0, BLOOD_OFFLINE=1 and BLOOD_CALLS=off. It uses disposable packages and private .blood stores. Set BLOOD_CACHE_DIR outside the package. The wrapper supplies BLOOD_STD_STORE. Do not freeze source synchronization during edits. blood rewrite --pass is a Blood maintenance facility.

## Updating language context

MIT files from Anomaly are in upstream/anomaly with LICENSE. See docs/precedents.md. Review the immutable checkout, license, release digests, skill, examples, docs, store version and compiler help. Update nix/blood.nix explicitly and regenerate the bundle with the reviewed values.

```sh
python3 scripts/pin.py "$CHECKOUT" "$FULL_REVISION" "$COMPILER_VERSION_LINE"
bash scripts/assets.sh
make ci
target/debug/rewrite-in-blood validate --upstream "$CHECKOUT"
make verify-examples
```

Review the file list, hash changes and compatibility tests before accepting any update. context blood selects the official skill alone. context rib-port selects migration guidance. Add --official for both, or --upstream PATH to verify a local bundle and emit the identical pinned text. Links do not recursively load. Preserve upstream notices and leave generated stores out of source control.

Author one SKILL.md per ID with simple name and description frontmatter matching skills.json. Include activation, decision evidence, a concrete mistake, output, stop and next link. Requires edges are acyclic. Navigation links may lead back to repair. Keep source-specific semantics in guides/ with a tested baseline and relative reference links. Review assets.txt after adding files. Never bundle private material.

## Local release

make dist builds and validates the release, archives the binary and licenses, checks SHA-256 and compares archive and packaged-crate catalogs. Check dist/ and target/package/. make docker-test builds a non-root CLI container and runs validate with networking disabled. The runtime contains no example toolchain. make clean removes Cargo outputs only. No publishing step.

## Versioning

Use [DateVer](https://date-ver.com/) with a UTC release day. Cargo versions use YYYYMMDD.N.0, where N starts at zero each day. Tag the tested commit with v followed by the Cargo version. For example, use v20261227.0.0 then v20261227.1.0. Keep historical evidence labeled with the CLI version that captured it.

## Adding a donor

Choose a narrow licensed helper with a real caller. Pin the clean revision, retain the notice and document exact extraction in corpus/ID/README.md. Copy the unchanged helper to source/original.rs and call it from a std-only main.rs. Before porting, write contract.json following corpus/top. Register one property by adding its uppercase ID and promise to properties, then give it literal examples with that property ID. Include at least ten cases overall. Compute each sha256 over the exact UTF-8 input. Mark only public examples public. Null means status 2 and invalid plus LF on stderr.

Add a native test and a Blood package with a single test. Record a unique correct substring, replacement, affected property and successful distinguishing case in mutation. Add the specimen to IDS in src/donor/mod.rs and review its exact file allowlist. Keep IDs unique and sorted. Run `bash scripts/assets.sh`, review assets.txt, then run `make ci donor-integration dist`. Check the compiled mutation and repair independently. Keep evaluator answers outside prepared agent directories. See [the workflow](docs/donors.md).

## Crossmatching

Use a C compiler for the three pinned Tree-sitter grammars at Cargo build time. Keep discovery free of subprocesses. Add source-location goldens to tests/cross and tests/crossmatch.py when extending resolution. Include a counterexample with a shadowed or ambiguous binding. Update the parser identity and support matrix when changing semantics. Run make crossmatch-test without language tools and make crossmatch-integration with the reviewed toolchain.

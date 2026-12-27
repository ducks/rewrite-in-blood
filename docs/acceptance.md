# Acceptance record

The initial directory had no Git repository or existing project checks. Tested Linux x86_64 CLI 0.1.0 with catalog e34474a1c10d8f62c17291f5bf8f3d3c164d3356e218370103481de7e2adff71. The catalog identifies embedded data. See README.md for compiler identities and docs/evidence for raw case decisions and mismatch excerpts.

| Gate | Observation |
|---|---|
| Portable CLI | Five Rust unit tests and two integration tests passed. make ci passed including rustfmt, Clippy with warnings denied and the offline script. |
| Unpacked release | Copied into a fresh temporary directory. PATH empty for the CLI. 93 assets and 19 skills validated. Both synthetic decisions reproduced and second creation attempts were rejected. Source file hashes remained unchanged. |
| Pin and ARF | Local checkout verification passed against the source archive. The installed legacy arf lacked check. Built ARF 20261210.0.0 from a copy in temporary storage. It accepted the generated structure and the filled draft, refused draft readiness. |
| Source-only fallback | With just /usr/bin on PATH the Python baseline was captured, the missing Blood compiler stopped example run with status 3 and no target comparison was claimed. |
| Full native | make verify-examples ran each sample twice from a copied binary. Every suite caught the intended tie regression, rechecked failed history with exit 4, matched after repair, and detected a later target edit. All example source hashes remained unchanged. |
| Packaging | make dist checked the archive SHA-256 and compared validate results from the unpacked release and a separate build of the packaged crate. make docker-test validated the non-root CLI image with network disabled. |
| Nix | Offline flake check, build, run and default development shell passed on a temporary source copy. The full shell required provisioning Go through the Nix cache. After provisioning, the offline full shell passed both repetitions of all three examples using the Nix-built CLI, Python 3.14.11, Rust 1.100.1 and Go 1.27.5. |

Each generated suite has a separate original snapshot. Local inspection copies in dist/runs/ use the matching local example directory as source. They were revalidated after rebinding the private source path. The distribution archive excludes all local workspaces.

No cutover or agent comparison. Draft review decisions still need a human owner. Capture digests bind recorded versions and bytes. They cannot establish who ran a project. Review production concerns independently.

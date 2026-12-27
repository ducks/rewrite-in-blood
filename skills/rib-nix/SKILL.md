---
name: rib-nix
description: Reproduce a clean toolchain boundary
---

# Reproduce a clean toolchain boundary

When builds vary inspect flake.lock, compiler version and linker. Run nix flake check --offline with cached inputs. Use a fresh HOME and BLOOD_CACHE_DIR, BLOOD_TOOLCHAIN=local and BLOOD_OFFLINE=1. Use a packaged std store and wrapped clang on NixOS.

## Judgment

A release ELF may need a patched interpreter. A missing loader is not a program failure.

Record tool versions and store provenance. Stop on bootstrap drift or implicit downloads.

Next when applicable → [rib-plan](../rib-plan/SKILL.md)

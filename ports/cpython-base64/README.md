# Porting the CPython Base64 command

Run from the repository root in a trusted toolchain environment. The checkout-only script runs the installed CPython module in isolated mode and builds the reviewed Blood package in temporary storage. The original module is never edited or distributed. The work directory includes a private absolute path to the local Python installation.

```sh
cargo build --locked
work=$(mktemp -d)
python3 -I ports/cpython-base64/run.py target/debug/rewrite-in-blood "$work/filter"
target/debug/rewrite-in-blood verify "$work/filter" --history negative  # exit 4
target/debug/rewrite-in-blood verify "$work/filter"
```

Use a matching Blood compiler on PATH or enter `nix develop .#full` first. Use a persistent scratch directory for evidence you want to keep beyond the shell.

The [CPython 3.14.10 implementation](https://github.com/python/cpython/blob/v3.14.10/Lib/base64.py) calls encode for piped input. It reads 57 bytes at a time. A generic Base64 function alone misses this framing. In the negative control a 60-byte chunk keeps the right alphabet and padding but the first LF is missing at byte 76 for a 58-byte input. Restore 57 and replay the original captures. The library function std.enc.base64_str supplies encoding. The adapter owns line breaks.

The [contract](contract.md) bounds the input. Each fixture cycles byte values 0 through 255 from zero. On CPython 3.14.10 and Blood 0.0.23 the mutation matched 6 of 11 cases and the repair matched 11 of 11. See [recorded summary](results.json). The harness imports external observations, so the CLI labels their execution unverified. Retain CPython for general use until actual caller limits and file behavior are independently checked.

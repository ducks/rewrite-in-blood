# 20261227.1.0

## What's new

- Install workspace-local skills for Codex, Claude Code and Claux with `rewrite-in-blood install <workspace>`.
- Watch the [Order Desk repair](https://github.com/ducks/rewrite-in-blood/tree/v20261227.1.0#five-minute-order-desk-repair) and replay a failing tie-break.
- Compare the [CPython Base64 filter](https://github.com/ducks/rewrite-in-blood/tree/v20261227.1.0/ports/cpython-base64) against Blood, including binary input, padding and line wrapping.
- Prepare four matched [Bloodwork contexts](https://github.com/ducks/rewrite-in-blood/tree/v20261227.1.0/integrations/bloodwork) for independent evaluation. No live model comparison is claimed.
- Run pinned native comparisons in GitHub Actions and report migration or compatibility issues using the new forms.

## Linux x86_64 download

Download both assets into the same directory and run:

```sh
sha256sum -c rewrite-in-blood-20261227.1.0-x86_64-linux.tar.gz.sha256
tar xzf rewrite-in-blood-20261227.1.0-x86_64-linux.tar.gz
cd rewrite-in-blood-20261227.1.0-x86_64-linux
./rewrite-in-blood validate
./rewrite-in-blood install --help
```

The archive contains the CLI and its embedded resources. Use the tagged source for the CPython port and Bloodwork scripts. Planning works offline. Fresh examples require Blood 0.0.23 and the corresponding source runtime.

Workspaces record the exact CLI version. Keep the previous binary for existing workspaces or initialize a separate workspace with this release.

# 20261227.0.0

First public release of Rewrite in Blood for x86_64 Linux.

- Assess migration feasibility offline using 19 embedded agent skills, three source guides and pinned Blood guidance.
- Initialize an isolated migration workspace and resume from source snapshots, contracts and captures.
- Reproduce three reference ports with deliberate faults and compare raw program output, errors and exit status.

Download the Linux archive and its adjacent checksum into one directory.

```sh
sha256sum -c rewrite-in-blood-20261227.0.0-x86_64-linux.tar.gz.sha256
tar xzf rewrite-in-blood-20261227.0.0-x86_64-linux.tar.gz
cd rewrite-in-blood-20261227.0.0-x86_64-linux
./rewrite-in-blood validate
./rewrite-in-blood tree
```

Planning needs no compiler. Fresh native examples require Blood 0.0.23 and the corresponding source runtime. The coding agent writes the port. No automatic translation or deployment. Keep the original binary for workspaces created with development version 0.1.0.

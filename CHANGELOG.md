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

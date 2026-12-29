"""Synthetic Python order queue. The Rust CLI only checks the receipt offline."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import time

HERE = Path(__file__).resolve().parent


def digest(path):
    if path.is_symlink() or path.resolve() != path or not path.is_file():
        raise ValueError("unsafe path")
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def encode(i, values):
    if len(values) != 4 or any(type(v) is not int or not 0 <= v <= 999999
                               for v in (i, *values)):
        raise ValueError("invalid snapshot")
    a, b, d, t = values
    return json.dumps(dict(v=1, id=i, op="lease", active=a, reported=b, deadline=d,
                           completed=t), separators=(",", ":")).encode("ascii")


def decode(i, data):
    for s in ("stale", "on-time", "late"):
        if data == f'{{"v":1,"id":{i},"decision":"{s}"}}'.encode("ascii"):
            return s
    raise ValueError("invalid response")


def call(path, sha, i, values):
    if digest(path) != sha:
        raise ValueError("changed executable")
    with tempfile.TemporaryDirectory() as cwd, tempfile.TemporaryFile() as out, \
            tempfile.TemporaryFile() as err, tempfile.TemporaryFile() as inp:
        inp.write(encode(i, values))
        inp.seek(0)
        deadline = time.monotonic() + 0.5
        p = subprocess.Popen([path], cwd=cwd, env={"LC_ALL":"C"}, stdin=inp,
                             stdout=out, stderr=err, start_new_session=True)
        try:
            p.wait(timeout=max(0, deadline-time.monotonic()))
        finally:
            try:
                os.killpg(p.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            p.wait()
        if p.returncode or os.fstat(err.fileno()).st_size > 4096 or os.fstat(out.fileno()).st_size > 256:
            raise ValueError("bridge failure")
        out.seek(0)
        return decode(i, out.read(257))


def queue(mode, cases, artifact=None, sha=None):
    seen, effects, trace = set(), [], []
    direct = attempts = 0
    for i, (name, order, values, expected, commit) in enumerate(cases):
        a, b, d, t = values
        local = blood = reason = None
        if mode != "candidate":
            direct += 1
            local = "stale" if a != b else "on-time" if t <= d else "late"
        if mode != "original":
            attempts += 1
            try:
                blood = call(artifact, sha, i, values)
            except (ValueError, OSError, subprocess.TimeoutExpired) as exc:
                reason = type(exc).__name__
                if mode == "candidate":
                    raise RuntimeError("closed before commit") from exc
        decision = blood if mode == "candidate" else local
        changed = decision == "on-time" and order not in seen
        if decision != expected or changed != commit:
            raise ValueError(f"contract failure at {name}")
        if changed:
            seen.add(order)
            effects.append([i, order, a, t])
        trace.append(dict(id=i, case=name, python=local, blood=blood,
                          reason=reason, decision=decision,
                          origin="blood" if mode=="candidate" else "python"))
    return dict(mode=mode, original_calls=direct, attempts=attempts, effects=effects, trace=trace)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["original","shadow","candidate"], nargs="?", default="original")
    parser.add_argument("--artifact", type=Path)
    parser.add_argument("--sha256")
    parser.add_argument("--rib", type=Path)
    parser.add_argument("--verification")
    parser.add_argument("--receipt")
    args = parser.parse_args()
    suite = HERE/"cases.json"
    cases = json.loads(suite.read_bytes())
    path = sha = None
    if args.mode != "original":
        path, sha = args.artifact.absolute(), args.sha256
    if args.mode == "candidate":
        check = subprocess.check_output([args.rib.absolute(), "--json", "bridge", "check",
                                         args.verification, args.receipt], timeout=30)
        result = json.loads(check)["data"]
        if (result["python"] != digest(Path(__file__).resolve()) or
                result["contract"] != digest(suite)):
            raise ValueError("changed adapter or suite")
        sha = result["artifact"]
        # Recheck this host without committing to the application queue.
        for i, (_, _, values, expected, _) in enumerate(cases):
            if call(path, sha, i, values) != expected:
                raise ValueError("Python adapter mismatch")
    report = queue(args.mode, cases, path, sha)
    report.update(schema_version=1, artifact=sha, host=digest(Path(__file__).resolve()),
                  preflight=len(cases) if args.mode=="candidate" else 0)
    print(json.dumps(report))


if __name__ == "__main__":
    main()

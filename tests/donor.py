"""Strict, native comparisons. Use a copied CLI outside the source tree."""
from pathlib import Path
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile

root = Path.cwd()
work = Path(tempfile.mkdtemp(prefix="rib-donor-"))
print("Evidence", work, flush=True)
binary = work / "rewrite-in-blood"
shutil.copy2(os.environ.get("BIN", "target/debug/rewrite-in-blood"), binary)
os.chdir(work)


def cli(*args, status=0, offline=False):
    env = {"PATH": ""} if offline else None
    p = subprocess.run([binary, "--json", *args], capture_output=True, env=env)
    assert p.returncode == status, (args, p.stderr)
    return json.loads(p.stderr if status else p.stdout)["data"]


def snapshot():
    return {str(p): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in (root / "corpus").rglob("*") if p.is_file()}


def run(specimen):
    print(specimen["id"], specimen["revision"], specimen["domain"], flush=True)
    print("Excluded", specimen["excluded"], flush=True)
    name = specimen["id"]
    _, _, prop, case = specimen["mutation"]
    bad = name + "-negative"
    mutant = cli("corpus", "run", name, "--output", bad, "--negative")
    diff = mutant["cases"][case]
    assert diff["assessment"] == "candidate_regression" and diff["property"] == prop
    assert all(diff[k]["exit"]["code"] == 0 for k in ("source", "target"))
    if name == "dns":
        assert diff["difference"]["field"] == "records.txt"
        assert diff["source"]["stdout"] == diff["target"]["stdout"]
    print(prop, (Path(bad) / "source" / case / "stdin").read_bytes(), diff["difference"])
    if name == "top":
        assert (Path(bad) / "reduced.txt").read_text() == "z 1\na 1"
        assert json.loads((Path(bad) / "reduction.json").read_text())["stop"] == "reduced"
    cli("verify", bad, status=4, offline=True)
    good = cli("corpus", "run", name, "--output", name)
    assert cli("verify", name, offline=True)["run"] == good
    assert all(c["assessment"] == "supported" for c in good["cases"].values())
    entry = cli("compatibility", "show", f"{name}.{prop}", "--run", name, offline=True)
    print("Repaired", len(good["cases"]), good["runtime"], good["compiler"]["version"])
    print(entry["capability"], entry["promise"], entry["history"][0]["outcome"])
    report = cli("report", name, offline=True)
    Path(name + ".json").write_text(json.dumps(report, indent=2))
    cli("export", "bloodwork", name, "--output", name + "-study", offline=True)
    cli("eval", "validate", name + "-study", offline=True)


before = snapshot()
mode = sys.argv[1] if len(sys.argv) > 1 else "all"
cli("compatibility", "validate", offline=True)
for key in (cli("corpus", "list") if mode == "all" else ["top"]):
    run(cli("corpus", "show", key))
if mode != "demo":
    repeat = cli("recheck", "--baseline", "top", "--toolchain",
                 os.environ.get("SECOND_BLOOD", "blood"), "--output", "repeat")
    assert repeat == cli("regression", "report", "top", "repeat", offline=True)
    print(repeat["comparison"], repeat["versions"])
    assert all(c["state"] == "preserved" for c in repeat["cases"].values()), repeat
    assert cli("regression", "report", "top", "top-negative")["comparison"] == "confounded"
if mode != "regression":
    demo = cli("corpus", "dispatch", "--output", "dispatch")
    for k in ("rule", "original", "input", "observation", "repaired", "shared_fault_fixture"):
        print(k, demo[k])
    assert demo["shared_fault_fixture"]["assessment"] == "contract_conflict"
    assert demo["original"]["delivered"] == [3, 3] and demo["stop"] == "reduced"
assert before == snapshot()

if mode == "all":
    # Imported metadata is descriptive, even with a new, self-consistent seal.
    sentinel = work / "DO-NOT-RUN"
    sentinel.write_text("#!/bin/sh\n: > RAN\n")
    sentinel.chmod(0o700)
    shutil.copytree("top", "imported")
    record = Path("imported/run.json")
    data = json.loads(record.read_text())
    data["compiler"]["requested"] = str(sentinel)
    data["reproduce"] = [str(sentinel)]
    data["private"] = "SECRET-SENTINEL"

    def seal():
        encoded = json.dumps(data, sort_keys=True, separators=(",", ":")).encode()
        record.write_bytes(encoded)
        Path("imported/run.sha256").write_text(hashlib.sha256(encoded).hexdigest())

    seal()
    cli("validate", "imported", offline=True)
    cli("report", "imported", offline=True)
    public = cli("export", "bloodwork", "imported", "--output", "clean", offline=True)
    assert public == json.loads(Path("top-study/bw006.json").read_text())
    assert not Path("RAN").exists()
    del data["cases"]["tie"]
    seal()
    assert cli("regression", "report", "top", "imported")["cases"]["tie"] == "removed"
    cli("verify", "imported", status=5)
    cli("init", "--from", "rust", "--source", root / "corpus/top/source",
        "--output", "assessment", offline=True)
    actual = cli("assess", "assessment", "--file", "main.rs", "--capability",
                 "top.ORDER", "--observation", "top", "--requirement",
                 "Unicode collation", offline=True)
    assert actual["decision"] == "investigate"
    assert actual["judgments"][-1]["evidence"]["evidence"] == "observed"
    assert before == snapshot()

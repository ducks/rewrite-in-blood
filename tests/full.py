"""Strict toolchain gate. No fallback to simulations."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

root = Path.cwd()
work = Path(tempfile.mkdtemp(prefix="rib-acceptance-"))
print(work, flush=True)
binary = work / "rewrite-in-blood"
shutil.copy2(os.environ.get("BIN", "target/debug/rewrite-in-blood"), binary)
os.chdir(work)


def cli(*args, code=0):
    result = subprocess.run([binary, "--json", *args], capture_output=True)
    assert result.returncode == code, (args, result.stdout, result.stderr)
    return json.loads(result.stderr if code else result.stdout)["data"]


def digest():
    return {p: hashlib.sha256(p.read_bytes()).hexdigest()
            for p in (root / "examples").rglob("*") if p.is_file()}


before = digest()
print(cli("validate"))
assert len(cli("tree")["skills"]) == 19
doctor = cli("doctor")
print(doctor, flush=True)
if not doctor["blood_match"]:
    raise SystemExit("Full gate requires matching Blood 0.0.23 on PATH")
cli("init", "--source", root / "examples/python-order", "--from", "python",
    "--output", "draft")
assert json.loads(Path("draft/artifacts/evidence.json").read_text())["draft"]
assert 'status = "draft"' in Path("draft/.arf/specs/migration.arf").read_text()
cli("assess", "draft")
arf = shutil.which("arf")
if arf and doctor["arf"] == "check available":
    subprocess.run([arf, "--project", "draft", "check"], check=True)
    assert subprocess.run([arf, "--project", "draft", "check", "--ready"]).returncode
else:
    print("Optional ARF validator unavailable")
for name, prop, byte in [("python-order","FIRST",2),("rust-lease","DEADLINE",0),("go-dispatch","SEQUENCE",0)]:
    prior = None
    for repeat in range(2):
        dest = Path(f"{name}-{repeat}")
        result = cli("example", "run", name, "--output", dest)
        failure = result["negative"]
        assert failure["property"] == prop and failure["difference"]["byte"] == byte
        assert prop in cli("verify", dest, "--history", "negative",code=4)["message"]
        summary = cli("verify", dest)["summary"]
        assert summary["matched"] == summary["total"] > 0
        assert cli("report", dest)["saved_comparison"] == summary
        cli("validate",dest)
        semantic = [summary["tested"],summary["total"],failure]
        if prior is not None:
            assert semantic == prior
        prior = semantic
        print(name, repeat, summary["matched"], failure, flush=True)
        if repeat == 1:
            with (dest / "blood/main.blood").open("a") as f:
                f.write("\n// changed\n")
            state = cli("next", dest)["next"]
            assert "stale target" in state
            print(state, flush=True)
            cli("verify",dest,code=5)
assert before == digest()
print("All original source hashes unchanged")

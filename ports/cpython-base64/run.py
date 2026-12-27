"""Compare a reviewed local CPython distribution with the bounded Blood filter."""
import base64
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
cli = Path(sys.argv[1]).resolve(strict=True)
work = Path(sys.argv[2]).absolute()
if work.exists() or work.is_symlink():
    raise SystemExit("Choose a fresh output path")
if sys.implementation.name != "cpython" or not sys.flags.isolated:
    raise SystemExit("Run with CPython -I")
blood = shutil.which("blood")
if not blood:
    raise SystemExit("Missing Blood. Enter nix develop .#full")
env = dict(PATH=os.environ["PATH"], LC_ALL="C", BLOOD_TOOLCHAIN="local",
           BLOOD_CALLS="off", BLOOD_OFFLINE="1", BLOOD_TOOLCHAIN_AUTO="0")


def command(*args, code=0):
    result = subprocess.run([cli, "--json", *args], capture_output=True, timeout=20)
    if result.returncode != code:
        raise RuntimeError((args, result.stdout, result.stderr))
    return json.loads(result.stderr if code else result.stdout)["data"]


def save(path, value):
    path.write_text(json.dumps(dict(schema_version=1, **value), indent=2))


def capture(run, side, args, cwd):
    for case in cases:
        name = case["id"]
        dest = work / "captures" / run / side / name
        dest.mkdir(parents=True)
        raw = (work / "fixtures" / name).read_bytes()
        r = subprocess.run(args, input=raw, capture_output=True, cwd=cwd, env=env, timeout=5)
        if r.returncode != 0 or r.stderr or len(r.stdout) > 8192:
            raise RuntimeError((name, r.returncode, r.stderr[:160]))
        for key, data in (("stdin", raw), ("stdout", r.stdout), ("stderr", r.stderr)):
            (dest / key).write_bytes(data)
        save(dest / "exit.json", dict(termination="exit", code=r.returncode))


source = Path(base64.__file__).resolve()
if source.name != "base64.py":
    raise SystemExit("Requires an installed CPython base64.py")
command("init", "--source", source.parent, "--from", "python", "--output", work)
art = work / "artifacts"
review = art / "review.json"
review.write_text(json.dumps(dict(goal="Extract the bounded stdin encoder", files=[source.name],
    benefit="Preserve wrapped binary output in a native filter", features=[
    ["encode", "encode attachment", source.name, "std.enc.base64_str", "documented_only",
     "std/enc/base64.blood", "line wrapping", "retain Python", "slice"],
    ["options", "process flags", source.name, "CPython", "retained",
     "main()", "interactive input", "retain Python", "outside"]])))
command("assess", work, "--review", review)
shutil.copyfile(here / "contract.md", art / "contract.md")
cases = []
for n in (0, 1, 2, 3, 56, 57, 58, 114, 115, 256, 4096):
    name = f"bytes-{n}"
    prop = "EMPTY" if not n else "PADDING" if n <= 3 else "ALPHABET" if n == 256 else "WRAP"
    cases.append(dict(id=name, property=prop, seed=0, origin="generated"))
    (work / "fixtures" / name).write_bytes(bytes(i % 256 for i in range(n)))
save(art / "contracts.json", dict(slice="cpython-base64", cases=cases, policy="exact",
     properties=sorted({c["property"] for c in cases}), excluded=["decode", "flags", "files", "TTY", "over 4096"]))
with tempfile.TemporaryDirectory() as scratch:
    temp = Path(scratch)
    env.update(HOME=scratch, BLOOD_CACHE_DIR=str(temp / "cache"))
    args = [sys.executable, "-I", "-B", "-m", "base64"]
    capture("negative", "source", args, temp)
    src = work / "captures/negative"
    tools = dict(runtime=f"CPython {sys.version.split()[0]}", source=["python3", *args[1:]],
                 target=["./app"], environment={"LC_ALL":"C","HOME":"temporary","BLOOD_OFFLINE":"1"})
    save(src / "tools.json", tools)
    command("baseline", work, "--run", "negative")
    (art / "plan.md").write_text("After capture, build the filter and run rewrite-in-blood verify .\n"
                                   "To roll back continue using python3 -m base64.\n")

    def compiler(*argv):
        return subprocess.run([blood, *argv], cwd=package, env=env, stdin=subprocess.DEVNULL,
                              capture_output=True, check=True, timeout=120, text=True).stdout.strip()

    package = temp / "package"
    shutil.copytree(here / "blood", package)
    tools["blood"] = compiler("-V")
    expected = command("doctor")
    if not expected["blood_match"] or tools["blood"] != expected["blood"]:
        raise SystemExit("Incompatible compiler")
    original = (package / "main.blood").read_text()
    for run in ("negative", "repaired"):
        dest = work / "captures" / run
        code = original
        if run == "negative":
            code = code.replace("width: u64 = 57", "width: u64 = 60")
            (art / "history/negative.blood").write_text(code)
        else:
            shutil.copytree(src / "source", dest / "source")
        (package / "main.blood").write_text(code)
        for file in ("main.blood", "package.blood"):
            shutil.copyfile(package / file, work / "blood" / file)
        if run == "repaired":
            tests = compiler("test")
            if "passed=1" not in tests:
                raise RuntimeError(tests)
            tools["tests"] = {"blood":tests}
            compiler("check")
            compiler("lint")
        compiler("build", "-o", "app")
        tools["binary_sha256"] = hashlib.sha256((package / "app").read_bytes()).hexdigest()
        save(dest / "tools.json", tools)
        capture(run, "target", [package / "app"], package)
        result = command("import", work, "--run", run)
        if run == "negative":
            command("verify", work, code=4)
            if not any(f["case"] == "bytes-58" and f["property"] == "WRAP" and
                       f["difference"]["byte"] == 76 for f in result["failures"]):
                raise RuntimeError("Mutation missed WRAP")
        else:
            command("verify", work)
        print(run, result["matched"], "of", result["total"])
command("report", work)
print(work)

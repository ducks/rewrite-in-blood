"""Disposable probes. Only reviewed, fixed commands. Log each direction separately."""
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile
import tomllib

here = Path(__file__).resolve().parent
root = here.parents[1]
work = Path(tempfile.mkdtemp(prefix="rib-probes-"))
print(work, flush=True)
env = dict(os.environ, HOME=str(work), BLOOD_CACHE_DIR=str(work/"cache"),
           BLOOD_OFFLINE="1", BLOOD_TOOLCHAIN_AUTO="0", BLOOD_TOOLCHAIN="local",
           BLOOD_CALLS="off", RUSTUP_HOME=os.environ.get("RUSTUP_HOME", str(Path.home()/".rustup")),
           RUSTUP_AUTO_INSTALL="0")
rows = [[*x, ["invalid","stale","on-time","late"].index(s)]
        for _, _, x, s, _ in json.loads((root/"solutions/bridge/cases.json").read_bytes())]
rows.append([1000000,0,0,0,0])
report = {"schema_version":1, "platform":platform.platform(), "cases":rows}
for direction in ("import","export","wasm"):
    d = work/direction
    shutil.copytree(here/("export" if direction=="wasm" else direction), d)
    log = report[direction] = {"commands":[]}

    def run(*args, **extra):
        entry = {"argv":args}
        log["commands"].append(entry)
        p = subprocess.run(args, cwd=d, env={**env, **extra}, capture_output=True,
                           text=True, timeout=120 if args[0]=="blood" else 15)
        entry.update(code=p.returncode, stdout=p.stdout[:8192], stderr=p.stderr[:4096])
        p.check_returncode()
        return p.stdout.strip()

    try:
        pin = tomllib.loads((root/"upstream/blood.lock.toml").read_text())["compiler"]
        if run("blood","-V") != pin:
            raise ValueError("wrong compiler")
        run("blood","guide","ffi")
        run("blood","build","--help")
        (d/"cases.rs").write_text(json.dumps(rows))
        if direction=="import":
            run("rustc","-V")
            (d/"vendor").mkdir()
            shutil.copy(root/"examples/rust-lease/lib.rs",d)
            src = d/"main.blood"
            checks = [f"        if Rust.decide({a}, {b}, {c}, {t}) != {s} {{ return 1 }}"
                      for a,b,c,t,s in rows]
            src.write_text("\n".join("\n".join(checks) if "if Rust.decide" in line else line
                                     for line in src.read_text().splitlines())+"\n")
            run("rustc","--edition=2024","-O","--crate-type","staticlib","-C","panic=abort","decision.rs","-o","vendor/libdecision.a")
            run("blood","build","-o","app")
            run("./app")
        elif direction=="export":
            run("rustc","-V")
            run("ld","--version")
            run("blood","build","app","--emit","cdylib","--emit-header","out.h","-o","liblease.so")
            if " T lease\n" not in run("nm","-D","liblease.so")+"\n":
                raise ValueError("missing symbol")
            run("rustc","--edition=2024","caller.rs","-L",".","-o","caller")
            run("ldd","caller", LD_LIBRARY_PATH=str(d))
            run("./caller", LD_LIBRARY_PATH=str(d))
        else:
            run("wasm-ld","--version")
            run("node","-v")
            run("blood","build","app","--target","wasm32-unknown-unknown","--emit","cdylib","-o","app.wasm")
            run("node","caller.js")
        log["status"] = "conformance-tested"
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        log.update(status="missing tool" if isinstance(error, FileNotFoundError) else "inconclusive",
                   reason=str(error))
    print(direction, log["status"], log.get("reason",""), flush=True)
    (work/"probe.json").write_text(json.dumps(report, indent=2))
if any(report[k]["status"]!="conformance-tested" for k in ("import","export","wasm")):
    raise SystemExit(3)

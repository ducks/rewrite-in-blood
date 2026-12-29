"""Run from the Rust checkout with a fresh external destination."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys


def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def cmd(*args):
    return subprocess.check_output(args, text=True, timeout=30).strip()


def freeze(out):
    root = Path.cwd()
    if out.resolve().is_relative_to(root):
        raise ValueError("freeze outside repository")
    out.mkdir(mode=0o700)
    files = json.loads(Path(__file__).with_name("allow.json").read_text())
    hashes = {}
    extracted = []
    prefixes={"Makefile":(3384,b"\n# Autotransfusion"),"README.md":(10206,b"\n## Autotransfusion"),"ROADMAP.md":(1349,b"\n## Autotransfusion"),"src/bridge/tests.rs":(4524,b"\n/// Opt-in, real Rust caller")}
    for name, want in files.items():
        p = Path(name)
        if (p.is_absolute() or '..' in p.parts or p.resolve()!=root/p or
                not p.is_file()):
            raise ValueError(f"G0 drift or unsafe input {name}")
        dst = out/"source"/p
        dst.parent.mkdir(parents=True,exist_ok=True)
        data=p.read_bytes()
        if name in prefixes and sha(p)!=want:
            size,marker=prefixes[name]
            if not data[size:].startswith(marker):
                raise ValueError("unexpected G0 suffix")
            extracted.append(name)
            data=data[:size]
        if hashlib.sha256(data).hexdigest()!=want:
            raise ValueError("G0 drift "+name)
        dst.write_bytes(data)
        hashes[name] = sha(dst)
    if hashes!=files:
        raise ValueError("snapshot changed")
    rust = {n:h for n,h in hashes.items() if n.startswith("src/") and n.endswith(".rs")}
    record = dict(schema_version=1,pre_milestone_prefixes=extracted, generation="G0", files=hashes, rust=rust,
                  rust_digest=hashlib.sha256(json.dumps(rust,sort_keys=True).encode()).hexdigest(),
                  commit=cmd("git","rev-parse","HEAD"),
                  changes=cmd("git","status","--porcelain","-uall","--",*files).splitlines(),
                  compiler=cmd("rustc","-vV"),cargo=cmd("cargo","-V"),features="default",
                  build=["cargo","build","--release","--locked","--offline"],
                  blood_resources=[k for k in files if k.endswith(".blood")])
    (out/"freeze.json").write_text(json.dumps(record,indent=2)+"\n")
    print(record["rust_digest"])


if __name__=="__main__":
    freeze(Path(sys.argv[1]))

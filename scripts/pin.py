"""Run only after reviewing the named source archive and licensing."""
import hashlib, pathlib, sys, shutil
root = pathlib.Path(sys.argv[1])
out = pathlib.Path("upstream")
files = ["LICENSE","skills/blood/SKILL.md","skills/blood/references/language.md","skills/blood/references/traps.md","skills/blood/references/errors.md","docs/guide/packages.md"]
with (out/"blood.lock.toml").open("w") as f:
    print('repository = "https://github.com/anomalyco/blood"\nrevision = "'+sys.argv[2]+'"\nlicense = "MIT"\ncompiler = "'+sys.argv[3]+'"\n[files]',file=f)
    for name in files:
        dest = out/"anomaly"/name
        dest.parent.mkdir(parents=True,exist_ok=True)
        shutil.copyfile(root/name,dest)
        print(f'"{name}" = "{hashlib.sha256(dest.read_bytes()).hexdigest()}"',file=f)

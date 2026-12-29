"""Strict live gate. Copy just the installed CLI outside the checkout."""
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

work = Path(tempfile.mkdtemp(prefix="rib-live-"))
print(work, flush=True)
rib = work/"rib"
shutil.copy2(os.environ.get("BIN","target/release/rewrite-in-blood"), rib)
os.chdir(work)
offline = dict(PATH="", TMPDIR=str(work))
live = dict(os.environ, TMPDIR=str(work))
root = work/"run"


def cli(*args, code=0, env=offline):
    p = subprocess.run([rib,"--json","bridge",*args], env=env, capture_output=True, timeout=300)
    assert p.returncode == code, (args,p.returncode,p.stderr[:512])
    return json.loads(p.stderr if code else p.stdout)["data"]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_json(name, data):
    (work/name).write_text(json.dumps(data, indent=2))


def python(*args, code=0):
    p = subprocess.run([sys.executable,"-I",root/"host.py",*args], env=offline,
                       capture_output=True, timeout=60)
    assert p.returncode == code, (args,p.stderr[:512])
    if code == 0:
        return json.loads(p.stdout)


sentinel = work/"sentinel"
marker = work/"launched"
sentinel.write_text(f"#!/bin/sh\n: > {marker}\n")
sentinel.chmod(0o700)
baseline = cli("run","--artifact",sentinel,"--verification","../bad","--receipt","bad")
assert not marker.exists()
assert cli("run","--artifact","absent")["visible"]==baseline["visible"]
demo = cli("demo",root,env=live)
assert demo["before"] == sha(rib) == demo["after"]
assert demo["shared_error"]["verdict"]=="contract_conflict"
assert demo["swapped_fields"]["blood"]=="on-time"
good = root/"repaired"
bad = root/"broken"
v = root/"repaired-verification"
old = root/"broken-verification"
receipt = demo["repaired"]["verification"]["receipt"]
failed = demo["broken"]["verification"]["receipt"]
assert not cli("report",old)["results"]["supported"]
assert cli("report",v)["current"]
assert cli("check",v,receipt)["artifact"] == sha(good)
bind = ["--verification",v,"--receipt",receipt]
choice = ["run","--mode","candidate",*bind,"--artifact",good]
cli("run","--mode","candidate","--artifact",bad,"--verification",old,"--receipt",failed,code=3)
cli("run","--mode","candidate",*bind,"--artifact",sentinel,"--fallback",code=5)
cli("run","--mode","shadow","--artifact",good,"--sha256",sha(good),"--fallback",code=3)
assert not marker.exists()
assert cli("run","--mode","shadow","--artifact",bad,"--sha256",sha(bad))["visible"]==baseline["visible"]
for data,status,out,err in [(b"01 1 9 9\n",0,b"on-time\n",b""),(b"1 1 10 11",0,b"late\n",b""),(b"0 1 0 1",0,b"stale\n",b""),(b"-1 1 1 1",2,b"",b"invalid\n")]:
    result=subprocess.run([rib,"bridge","decide",*choice[1:]],input=data,env=offline,capture_output=True,timeout=30)
    assert (result.returncode,result.stdout,result.stderr)==(status,out,err)
observed = cli(*choice)
assert observed["counts"]["original_calls"]==0 and observed["counts"]["candidate_calls"]==7
assert observed["visible"]==baseline["visible"]
assert observed["visible"]["effects"]==[[0,"A",0,0],[5,"C",1,0],[6,"D",999999,999999]]
assert demo["broken"]["shadow"]["counts"]["disagreement"]==3
assert demo["repaired"]["shadow"]["counts"]["agreement"]==7

spec = importlib.util.spec_from_file_location("pilot",root/"host.py")
host = importlib.util.module_from_spec(spec)
spec.loader.exec_module(host)
for i, (_,_,x,_,_) in enumerate(json.loads((root/"cases.json").read_bytes())):
    assert host.encode(i,x)==(v/f"captures/target/{i}/stdin").read_bytes()
for x in [True, "０", -1, 1.0, 1000000, 2**53+1, None]:
    try:
        host.encode(0,[x,0,0,0])
        raise AssertionError(x)
    except ValueError:
        pass
for b in [b"\xff", b'{"v":1,"id":false,"decision":"late"}', b'{"v":1,"id":0,"decision":"late"}\n']:
    try:
        host.decode(0,b)
        raise AssertionError(b)
    except ValueError:
        pass
py = {"original":python(), "shadow":python("shadow","--artifact",bad,"--sha256",sha(bad)),
      "candidate":python("candidate","--artifact",good,"--rib",rib,*bind)}
assert py["shadow"]["trace"][0]["blood"]=="late"
assert py["candidate"]["original_calls"]==0
assert [t["decision"] for t in py["candidate"]["trace"]]==observed["visible"]["stdout"]
good.rename(work/"lost")
try:
    cli(*choice,code=5)
    fallback = cli(*choice,"--fallback")
    assert fallback["counts"]["fallbacks"]==7 and fallback["visible"]==baseline["visible"]
    python("candidate","--artifact",good,"--rib",rib,*bind,code=1)
    py["rollback"]=python("original","--artifact",sentinel)
    assert py["rollback"]["attempts"]==0 and not marker.exists()
    assert cli("rollback")["counts"]["launch_attempts"]==0
finally:
    (work/"lost").rename(good)
assert all(p["effects"]==observed["visible"]["effects"] for p in py.values())
write_json("python.json",py)

plan = root/"plan"
for file in [plan/"cross/artifacts/selection.json",plan/"source/lib.rs",
             plan/"cross/artifacts/plan.md",v/"captures/target/0/stdout"]:
    data=file.read_bytes()
    try:
        file.write_bytes(data+b" ")
        cli(*choice,code=3)
    finally:
        file.write_bytes(data)
manifest=plan/"boundary.json"
data=manifest.read_bytes()
try:
    for key in ("transport","caller","contract","interface","schema_version"):
        value=json.loads(data)
        value[key]=f"$(touch {marker})"
        manifest.write_text(json.dumps(value))
        assert not cli("report",v)["current"]
        cli(*choice,code=3)
finally:
    manifest.write_bytes(data)
assert not marker.exists()
link=work/"link"
link.symlink_to(v)
cli("report",link,code=3)
cli("report","../other",code=3)
cli("verify",plan,bad,root/"fresh-failure",code=4)
assert cli("report",root/"fresh-failure")["results"]==cli("report",old)["results"]
cli("verify",plan,good,old,code=5)
assert sha(old/"verification.json")==failed
write_json("verdict.json",cli("experiment",env=live))
bench = cli("bench",good,v,receipt,env=live)
write_json("bench.json",bench)
for group in bench["profiles"]:
    assert len(group["summary"])==4 and all(t["error"] is None for t in group["trials"])
print("Live Rust and Python, rollback, negative controls, verdict and smoke benchmark passed")

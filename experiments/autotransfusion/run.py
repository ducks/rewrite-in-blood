"""Finite local rebuilds. Authoring is deliberately not a build step."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

from compare import GENS, compare
from freeze import freeze
from lab import (HERE, PIN, baseline, files, frozen, gate, load, prepare,
                 require, review_second, rust_evidence, save, sha)

ROOT=HERE.parents[1]
RUST_ENV=dict(os.environ,CARGO_NET_OFFLINE="true",RUSTUP_AUTO_INSTALL="0")


def execute(args,cwd,log,env,timeout=300):
    log.parent.mkdir(exist_ok=True,parents=True)
    with log.open("xb") as stream:
        p=subprocess.run(args,cwd=cwd,env=env,stdout=stream,stderr=subprocess.STDOUT,timeout=timeout)
    require(not p.returncode,f"command failed: {args}, see {log}")


def rust(w):
    freeze(w/"G0")
    g=w/"G0"
    cache=ROOT/"target/auto-rust"
    cache.mkdir(exist_ok=True,parents=True)
    env=dict(RUST_ENV,CARGO_TARGET_DIR=str(cache),TMPDIR=str(cache))
    execute(["cargo","test","--locked","--offline"],g/"source",g/"tests.log",env)
    execute(load(g/"freeze.json")["build"],g/"source",g/"build.log",env)
    shutil.copy2(cache/"release/rewrite-in-blood",g/"rib")
    frozen(w)
    print("G0",sha(g/"rib"),flush=True)


def blood(w,gen,src):
    require(src is not None and src.is_dir(),f"{gen} source absent. Supply a previously authored package.")
    require(not src.is_symlink() and all((src/n).is_file() and not (src/n).is_symlink()
            for n in ("package.blood","main.blood")),"expected two regular Blood inputs")
    if gen=="G2":
        require((w/"B/inputs.json").is_file(),"prepare B first")
        require(sha(src/"main.blood")!=sha(w/"G1/main.blood"),"G1 rebuild cannot stand in for G2")
    else:
        require((w/"G0/reference/predictions.json").is_file(),"baseline first")
    target=w/gen
    target.mkdir()
    pkg=target/"package"
    pkg.mkdir()
    for name in ("main.blood","package.blood"):
        shutil.copyfile(src/name,pkg/name)
    shutil.copyfile(src/"main.blood",target/"main.blood")
    tool=shutil.which("blood")
    require(tool,"missing Blood")
    commands=[]
    with tempfile.TemporaryDirectory(dir=target) as cache:
        env=dict(PATH=os.environ["PATH"],HOME=str(target),BLOOD_CACHE_DIR=cache,
                 BLOOD_TOOLCHAIN="local",BLOOD_TOOLCHAIN_AUTO="0",BLOOD_OFFLINE="1",BLOOD_CALLS="off")
        def call(*args):
            start=time.monotonic_ns()
            log=target/f"step-{len(commands)}.log"
            execute([tool,*args],pkg,log,env,120)
            commands.append(dict(argv=["blood",*args],log=log.name,elapsed_ns=time.monotonic_ns()-start))
            return log.read_text()
        require(call("-V").strip()==PIN,"wrong Blood version")
        for cmd in ("test","check","lint"):
            call(cmd)
        call("build","-o","../rib")
        if gen=="G1":
            source=(pkg/"main.blood").read_text()
            for name,old,new in [
                ("mutant","return reply(op,std.json.encode(text))?",'return reply(op,std.json.encode("omitted"))?'),
                ("wrong",'return "contract_conflict"','return "supported"')]:
                require(source.count(old)==1,"mutation site changed")
                try:
                    (pkg/"main.blood").write_text(source.replace(old,new))
                    shutil.copyfile(pkg/"main.blood",target/("mutation.blood" if name=="mutant" else "wrong.blood"))
                    call("build","-o","../"+name)
                finally:
                    (pkg/"main.blood").write_text(source)
    save(target/"build.json",dict(schema_version=1,generation=gen,compiler=PIN,
         compiler_wrapper=sha(Path(tool)),commands=commands,source=files(pkg),
         artifact=sha(target/"rib"),origin="rebuild of supplied source"))
    shutil.copyfile(w/"G0/public/bundle.json",target/"bundle.json")
    require(sha(target/"bundle.json")==sha(w/"G0/public/bundle.json"),"resource packaging")
    print(gen,sha(target/"rib"),flush=True)


def pilot(w):
    execute(["cargo","test","--locked","--offline","--bin","rewrite-in-blood",
             "autotransfusion","--","--ignored"],ROOT,w/"pilot.log",
             dict(RUST_ENV,AUTO_BAD=str(w/"G1/wrong"),AUTO_GOOD=str(w/"G1/rib"),
                  AUTO_REPORT=str(w/"pilot.json")))
    result=load(w/"pilot.json")
    require(result["verified"]==sha(w/"G1/rib") and result["candidate"]["direct"]==0 and
            result["rollback"]["launches"]==0,"pilot failed")


def live_gate(w,i):
    g=w/f"G{i}"
    require(load(g/"build.json")["artifact"]==sha(g/"rib"),"artifact substitution")
    if i==1:
        pilot(w)
    for dest in ([w/"gate1"] if i==1 else [w/"gate2",w/"smoke"]):
        gate(w,g.name,dest,g/"rib",sha(g/"rib"),w/"G1/mutant",dest.name=="smoke")
    print(g.name,"gate passed",flush=True)


def report(path):
    doc=load(path)
    n=doc["denominator"]
    require(n and n==len(doc["cases"]),"no complete comparison")
    print("Recorded observations",doc["rust_source"])
    print("Native subsets",doc["subsets"],"of",doc["public_families"],"Rust command families")
    for key,score in doc["independent"].items():
        print(key,"contract",f"{score}/{n}")
    for key,score in doc["agreement"].items():
        print(key,"agreement",f"{score}/{n}")
    for row in doc["cases"]:
        if row["classification"]!="preserved":
            print(row["case"],row["classification"])
    print("Limits: lexical selection, one-case evidence, external capture and packaging, no full CLI.")


def main():
    stages=["freeze","baseline","build-g1","gate","prepare-g2","build-g2","compare"]
    parser=argparse.ArgumentParser()
    parser.add_argument("action",choices=[*stages,"integration","demo","report"])
    parser.add_argument("--run",type=Path)
    parser.add_argument("--g2",type=Path)
    args=parser.parse_args()
    if args.action=="demo":
        record=HERE/"recorded"
        pilot_data=load(record/"pilot.json")
        print("Replay · G0 selected",load(record/"provenance.json")["prediction"]["candidate"])
        print("Shadow 100",pilot_data["shadow"]["rows"][4]["blood"],"versus",pilot_data["shadow"]["rows"][4]["effective"])
        print("Verified direct calls",pilot_data["candidate"]["direct"],"rollback launches",pilot_data["rollback"]["launches"])
        for label in ("G1","G2"):
            print(label," → ".join(load(record/"actions.json")[label]))
        report(record/"summary.json")
        print("Shared-context second port. Replay only. G2 smoke passed. Stop at G2.")
        return
    if not args.run:
        parser.error("supply RUN with a private external directory")
    w=args.run.absolute()
    require(w.is_dir() and w.resolve()==w and not w.is_relative_to(ROOT)
            and w.stat().st_uid==os.getuid() and w.stat().st_mode&0o077==0,"use a private external run root")
    if args.action=="integration":
        require(args.g2 and (args.g2/"main.blood").is_file(),"missing independent G2 source")
        require(not any(w.iterdir()),"integration requires an empty run root")
    if args.action=="report":
        return report(w/"comparisons/summary.json")
    for stage in (stages if args.action=="integration" else [args.action]):
        if stage=="freeze":
            rust(w)
        elif stage=="baseline":
            baseline(w)
        elif stage=="build-g1":
            blood(w,"G1",ROOT/"ports/blood/g1")
        elif stage=="gate":
            live_gate(w,1)
        elif stage=="prepare-g2":
            print(prepare(w,w/"gate1",w/"B",w/"G1/rib"))
        elif stage=="build-g2":
            blood(w,"G2",args.g2)
        elif stage=="compare":
            live_gate(w,2)
            review_second(w,w/"B/clean room",w/"review")
            rust_evidence(w,w/"oracle",w/"gate1",w/"G1")
            compare(w,w/"comparisons",[w/g/"rib" for g in GENS])
            report(w/"comparisons/summary.json")


if __name__=="__main__":
    main()

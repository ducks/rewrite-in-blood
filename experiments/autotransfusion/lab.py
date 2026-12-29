"""External evaluator. Nothing in a candidate workspace supplies a command."""
import hashlib
import json
import os
from pathlib import Path
import resource
import re
import shutil
import subprocess
import tempfile
import time

HERE = Path(__file__).resolve().parent
SCOPE = json.loads((HERE/"scope.json").read_text())
PIN = "blood 0.0.23 (#1b505c10, store vintage #ce5d0f30)"
COMPONENT = "donor::run::verdict"
INIT = ["init","--source","subject","--from","rust","--output","work"]
STEPS = ["skills/"+s+"/SKILL.md" for s in (
    "rewrite-in-blood","rib-assess","rib-inventory","rib-characterize",
    "rib-specify","rib-plan","rib-port","rib-bridge")]
PUBLIC = {
    "help":["--help"], "invalid":["--not-a-real-option"],
    "tree":["tree"], "list":["list"], "guide":["guide","rust"],
    "show":["show","rib-verify"], "unknown":["context","not-a-skill"],
    "context":["context","rib-port","--with","rib-bridge","--with","rib-assess"],
    "init":INIT, "collision":INIT
}


def require(ok, why):
    if not ok:
        raise ValueError(why)


def load(path):
    return json.loads(path.read_bytes())


def save(path, data):
    path.parent.mkdir(exist_ok=True, parents=True)
    path.write_text(json.dumps(data,indent=2,ensure_ascii=False)+"\n")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def sha(path):
    return digest(path.read_bytes())


def files(root):
    result = {}
    for p in sorted(root.rglob("*")):
        require(not p.is_symlink(), "link in materialization")
        if p.is_file():
            require(p.stat().st_size <= 16000000 and len(result)<1000, "file budget")
            result[str(p.relative_to(root))] = sha(p)
        else:
            require(p.is_dir(),"non-regular file")
    return result


def source_id(subject):
    manifest = files(subject)
    names = (subject/"files.txt").read_text().splitlines()
    del manifest["files.txt"]
    require(names==sorted(manifest) and all(n.endswith(".rs") for n in names),"Rust allowlist")
    return digest(json.dumps(manifest,sort_keys=True).encode())


def frozen(w):
    root = w/"G0"
    f = load(root/"freeze.json")
    require(files(root/"source")==f["files"]==load(HERE/"allow.json"),"frozen source drift")
    require(f["rust"]=={k:v for k,v in f["files"].items() if k.startswith("src/") and k.endswith(".rs")},"wrong Rust selection")
    return f


def resources(w):
    src = w/"G0/source"
    catalog = load(src/"skills.json")
    names = ["skills.json"] + [f"skills/{s['name']}/SKILL.md" for s in catalog["skills"]]
    names += [f"guides/{s}.md" for s in catalog["guides"]]
    names += ["templates/entry.md","templates/roadmap.arf","templates/migration.arf","templates/plan.md"]
    data = [{"path":n,"body":(src/n).read_text()} for n in names]
    return dict(catalog=json.dumps(catalog,ensure_ascii=False,sort_keys=True,separators=(",",":")),
                skills=[dict(name=s["name"],requires=s["requires"]) for s in catalog["skills"]],
                files=data)


def materialize(w, dst, tiny=None):
    f = frozen(w)
    dst.mkdir(mode=0o700)
    src = dst/"subject"
    src.mkdir()
    if tiny:
        (src/"main.rs").write_text(tiny)
    else:
        for n in f["rust"]:
            (src/n).parent.mkdir(exist_ok=True,parents=True)
            shutil.copyfile(w/"G0/source"/n,src/n)
    (src/"files.txt").write_text("\n".join(sorted(files(src))))
    if not tiny:
        require(source_id(src)==f["rust_digest"],"not G0")
    save(dst/"bundle.json",resources(w))


def limits():
    resource.setrlimit(resource.RLIMIT_FSIZE,(8388608,8388608))
    resource.setrlimit(resource.RLIMIT_CPU,(8,9))
    resource.setrlimit(resource.RLIMIT_AS,(1073741824,1073741824))


def invoke(exe, cwd, args, dest, *, boxed=False, stdin=b""):
    """Box the candidate with no PATH, repository, evaluator or previous solution."""
    exe = exe.absolute()
    require(not exe.is_symlink() and exe.is_file(),"missing or linked binary")
    dest.mkdir(parents=True)
    before = files(cwd)
    cmd = [str(exe),*args]
    if boxed:
        # Mount only the ELF interpreter and libc. Never bind the compiler store.
        match = re.search(rb"/(?:nix/store/[^/\0]+/lib|lib64)/ld-linux-x86-64\.so\.2\0", exe.read_bytes())
        require(match,"unsupported ELF interpreter")
        loader=match.group()[:-1].decode()
        libc=Path("/usr/lib/libc.so.6")
        if not libc.exists():
            libc=Path(loader).parent/"libc.so.6"
        require(libc.is_file(),"missing local libc")
        cmd = ["bwrap","--unshare-all","--die-with-parent","--new-session",
               "--ro-bind",loader,loader,"--ro-bind",str(libc),"/lib/libc.so.6",
               "--ro-bind",str(libc),"/lib64/libc.so.6",
               "--ro-bind",str(libc),"/usr/lib/libc.so.6",
               "--ro-bind",str(libc),str(Path(loader).parent/"libc.so.6"),
               "--bind",str(cwd),"/run","--ro-bind",str(cwd/"subject"),"/run/subject",
               "--ro-bind",str(exe),"/rib","--tmpfs","/home","--dev","/dev",
               "--chdir","/run","--clearenv","--setenv","HOME","/home","/rib",*args]
        cmd[0] = shutil.which("bwrap") or "/usr/bin/bwrap"
    start = time.monotonic_ns()
    (dest/"stdin").write_bytes(stdin)
    with (dest/"stdout").open("wb") as out, (dest/"stderr").open("wb") as err:
        p = subprocess.run(cmd,cwd=cwd,env={"PATH":"","HOME":str(cwd)},input=stdin,
                           stdout=out,stderr=err,timeout=15,preexec_fn=limits)
    after = files(cwd)
    record = dict(schema_version=1, termination="exit" if p.returncode>=0 else "signal",
                  code=p.returncode, args=args, executable=sha(exe),boxed=boxed,
                  elapsed_ns=time.monotonic_ns()-start,
                  changes={k:after.get(k) for k in sorted(before.keys()|after.keys()) if before.get(k)!=after.get(k)})
    save(dest/"exit.json",record)
    if boxed:
        require(all(n.startswith("work/") for n in record["changes"]),"write outside work")
    require(not any(k.startswith("subject/") for k in record["changes"]),"source modified")
    return p.returncode,(dest/"stdout").read_bytes(),(dest/"stderr").read_bytes()


def envelope(obs):
    code,out,err=obs
    require(code>=0 and not (out if code else err),"termination or stream separation")
    doc=json.loads(err if code else out)
    require(doc["schema_version"]==1 and (not code or (doc["kind"]=="error" and doc["data"]["code"]==code)),"envelope")
    return doc


def baseline(w):
    f=frozen(w)
    root=w/"G0"
    exe=root/"rib"
    out=root/"reference"
    out.mkdir()
    cwd=root/"public"
    materialize(w,cwd)
    for name,args in PUBLIC.items():
        envelope(invoke(exe,cwd,["--json",*args],out/name))
    options={}
    def inventory(prefix):
        text=subprocess.check_output([exe,*prefix,"--help"],cwd=cwd,text=True,timeout=5)
        options[" ".join(prefix)]=text
        if "Commands:\n" in text:
            for line in text.split("Commands:\n",1)[1].split("\n\n",1)[0].splitlines():
                name=line.split()[0]
                if name!="help":
                    inventory([*prefix,name])
    inventory([])
    save(out/"invocations.json",options)
    families={k for k in options if k and " " not in k}
    require(families==set(SCOPE["native_targets"])|set(SCOPE["outside_native"]),str(families))
    for name,args in [
        ("scan",["analyze","subject/src","--goal","pilot","--explore","--output","scan"]),
        ("explain",["explain","scan",COMPONENT]),
        ("plan",["plan","scan","--candidate",COMPONENT,"--output","proposal"]),
        ("resume",["next","proposal"])]:
        obs=invoke(exe,cwd,["--json",*args],out/name)
        require(obs[0]==0,repr(obs[2][:320]))
    save(out/"predictions.json",dict(source=f["rust_digest"],binary=sha(exe),scope=SCOPE,
         analyzer=load(out/"explain/stdout")["data"],workspace=files(cwd/"proposal")))
    print(len(families),"families",len(options),"help entries",sha(exe))


def contract_bytes(w,skill):
    body=(w/"G0/source/skills"/skill/"SKILL.md").read_text()
    return (json.dumps(dict(data=body,kind="show",schema_version=1),
                       ensure_ascii=False,separators=(",",":"))+"\n").encode()


def observed(obs):
    code,out,err=obs
    return digest(f"{code}:{digest(out)}:{digest(err)}".encode())


def capture(root,obs):
    code,out,err=obs
    root.mkdir(parents=True,exist_ok=True)
    (root/"stdin").write_bytes(b"")
    (root/"stdout").write_bytes(out)
    (root/"stderr").write_bytes(err)
    save(root/"exit.json",dict(schema_version=1,termination="exit",code=code))


def attach(cwd,expected,left,right,target):
    workspace=cwd/"work"
    base=workspace/"artifacts"
    key="reviewed"
    for side,obs in (("source",left),("target",right)):
        capture(workspace/"captures/trial"/side/key,obs)
    spec=base/"contracts.json"
    save(spec,dict(schema_version=1,source=source_id(cwd/"subject"),policy="exact",
                   id=key,input=digest(b""),expected=observed(expected)))
    (base/"target.sha256").write_text(target)
    save(base/"evidence.json",dict(schema_version=1,contract=sha(spec),target=target))


def check_context(data):
    require([x["path"] for x in data]==STEPS,"prerequisite order")
    require(all(digest(x["body"].encode())==x["sha256"] for x in data),"skill integrity")


def public(w,gen,root,exe,identity,tiny=None):
    cwd=root/"clean room"
    materialize(w,cwd,tiny)
    log=root/"raw"
    def run(name,args,status=0):
        require(sha(exe)==identity,"artifact substitution")
        result=invoke(exe,cwd,["--json",*args],log/name,boxed=True)
        require(result[0]==status,f"{name}: expected {status}, saw {result[0]}, {result[2][:200]!r}")
        doc=envelope(result)
        changes=load(log/name/"exit.json")["changes"]
        if name not in ("init","plan","retain","unknown-call"):
            require(not changes,"unexpected write "+name)
        return doc["data"]
    for name,args in PUBLIC.items():
        data=run(name,args,dict(invalid=2,collision=5,unknown=2).get(name,0))
        if name in ("list","tree","show","guide","unknown","context"):
            stream="stderr" if name=="unknown" else "stdout"
            require(load(log/name/stream)==load(w/"G0/reference"/name/stream),name+" drift")
        if name=="help":
            require("Usage:" in data and "context" in data,"help")
        if name=="context":
            check_context(data)
        if name=="init":
            expected={item["path"] for item in resources(w)["files"]}
            expected.update(["migration.json","artifacts/source.sha256","AGENTS.md","CLAUDE.md",
                             ".arf/roadmap.arf",".arf/specs/migration.arf"])
            require(set(files(cwd/"work"))==expected,"unexpected files after init")
            require(data["draft"] and data["intent"]=="port-one-slice","initialization")
            for f in resources(w)["files"]:
                require((cwd/"work"/f["path"]).read_text()==f["body"],"resource changed")
            for n in (".arf/roadmap.arf",".arf/specs/migration.arf"):
                require((cwd/"work"/n).read_bytes()==(w/"G0/public/work"/n).read_bytes(),"ARF")
    return cwd,run


def guide(w,gen,root,exe,identity,tiny=None):
    root.mkdir()
    cwd,run=public(w,gen,root,exe,identity,tiny)
    chosen="tally" if tiny else COMPONENT
    plan=["plan","work","--candidate",chosen]
    if tiny:
        for key,fn,want in [("retain","persist","retain"),("unknown-call","dispatch","investigate")]:
            require(run(key,["plan","work","--candidate",fn])["decision"]==want,key)
    selection=run("plan",plan)
    require(selection["candidate"]==chosen and selection["decision"]=="compare"
            and selection["analysis"]==source_id(cwd/"subject"),"selection")
    require(set(load(root/"raw/plan/exit.json")["changes"])=={
        "work/artifacts/selection.json","work/artifacts/decision","work/artifacts/plan.md"},"unexpected plan writes")
    require("roll back" in (cwd/"work/artifacts/plan.md").read_text(),"rollback")
    require(run("missing",["next","work"])["next"]=="baseline","missing baseline")
    return cwd,run,plan


TINY="""pub fn tally(a: u32, b: u32) -> bool {
    a < b
}
pub fn persist() {
    std::fs::write("out", "value").unwrap()
}
pub fn dispatch(callback: fn()) {
    callback()
}
"""


def gate(w,gen,root,exe,identity,mutant,tiny=False):
    cwd,run,plan=guide(w,gen,root,exe,identity,TINY if tiny else None)
    skill="rib-services" if tiny else "rib-ownership"
    args=["--json","show",skill]
    expected=(0,contract_bytes(w,skill),b"")
    # Produce the oracle and mutation outside the boxed guide's filesystem.
    probe=root/"probe"
    materialize(w,probe,TINY)
    left=invoke(w/"G0/rib",probe,args,root/"observations/G0")
    wrong=invoke(mutant,probe,args,root/"observations/mutation",boxed=True)
    right=invoke(exe,probe,args,root/"observations/repair",boxed=True)
    require(left==expected==right and wrong!=left and wrong[0]==0,"mutation and repair")
    def check(key,want):
        actual=run(key,["next","work"])["next"]
        require(actual==want,f"{key}: {actual} != {want}")
    attach(cwd,expected,left,wrong,sha(mutant))
    check("mismatch","repair")
    run("verify-failure",["verify","work"],4)
    attach(cwd,expected,wrong,wrong,sha(mutant))
    check("common-wrong","conflict")
    attach(cwd,expected,left,(1,left[1],b""),identity)
    check("nonzero","repair")
    attach(cwd,expected,left,right,identity)
    check("repair","review")
    run("verify",["verify","work"])
    require(run("status",["status","work"])["next"]=="review","status")
    report=run("report",["report","work"])
    require(report["executed"]==1 and not report["release_ready"] and str(w) not in json.dumps(report),"report")
    art=cwd/"work/artifacts"
    (art/"target.sha256").write_text("0"*64)
    check("substitution","stale")
    attach(cwd,expected,left,right,identity)
    contract=load(art/"contracts.json")
    contract["policy"]="lf"
    save(art/"contracts.json",contract)
    check("policy","stale")
    attach(cwd,expected,left,right,identity)
    (cwd/"work/captures/trial/target/reviewed/stdout").unlink()
    check("missing-case","incomplete")
    save(art/"evidence.json",{})
    check("empty","stale")
    attach(cwd,expected,left,right,identity)
    source=cwd/"subject"/("main.rs" if tiny else "src/main.rs")
    with source.open("ab") as f:
        f.write(b"\n// isolated drift\n")
    check("stale","stale")
    run("stale-plan",plan,5)
    catalog=load(cwd/"bundle.json")
    for name,dep in [("cycle","rib-port"),("broken-link","absent")]:
        next(s for s in catalog["skills"] if s["name"]=="rib-assess")["requires"]=[dep]
        save(cwd/"bundle.json",catalog)
        run(name,["context","rib-port"],2)
    save(root/"passed.json",dict(schema_version=1,generation=gen,executable=identity,
         source=load(root/"raw/plan/stdout")["data"]["analysis"],core=SCOPE["core"],case=skill))


def prepare(w,gate_root,out,exe):
    proof=load(gate_root/"passed.json")
    require(proof["generation"]=="G1" and proof["core"]==SCOPE["core"]
            and proof["executable"]==sha(exe) and proof["source"]==frozen(w)["rust_digest"],"G1 gate")
    secret=os.urandom(32).hex()
    (out.parent/(out.name+".excluded")).write_text(secret)
    cwd,_,_=guide(w,"G1",out,exe,proof["executable"])
    shutil.copyfile(exe,cwd/"rib",follow_symlinks=False)
    (cwd/"rib").chmod(0o500)
    save(cwd/"context.json",load(out/"raw/context/stdout"))
    save(cwd/"scope.json",SCOPE)
    shutil.copyfile(HERE/"contract.md",cwd/"contract.md")
    shutil.copyfile(HERE/"skills/rib-autotransfusion/SKILL.md",cwd/"SKILL.md")
    plan=(cwd/"work/artifacts/plan.md").read_text()
    action=load(out/"raw/missing/stdout")["data"]["next"]
    handoff=f"""# G2 handoff

Start in this clean room with `./rib --json next work`. The next action is {action}.
Run `./rib --json context rib-port --with rib-bridge`. Read SKILL.md, contract.md, context.json, scope.json,
work/artifacts/selection.json and the plan below. Use the Rust files in subject only.
Their sorted name-to-SHA-256 map hashes to {source_id(cwd/"subject")}.
The installed guide hashes to {sha(exe)}. Supply the pinned {PIN} separately.
Use only the public bundle, this room and the supplied compiler. No network,
G0 executable, G1 source, reference answers, prior caches or external evaluator.
Write fresh source in result/package.blood and result/main.blood.
Run blood test, blood check, blood lint and blood build -o rib in result.
Return source and build records separately to the external evaluator for the seven
workflow checks in scope.json. Stop after a fresh fixture smoke test. Do not start G3.

{plan}"""
    (cwd/"G2-HANDOFF.md").write_text(handoff)
    manifest=files(cwd)
    for n in manifest:
        require((n.startswith(("subject/","work/")) or n in
                ("scope.json","contract.md","SKILL.md","bundle.json","context.json","G2-HANDOFF.md","rib"))
                and not n.endswith(".blood") and ".git" not in Path(n).parts,"answer exposure")
        if n!="rib":
            data=(cwd/n).read_bytes()
            require(secret.encode() not in data and str(w).encode() not in data,"sentinel or path leak")
    for i,location in enumerate((out.parent/(out.name+".excluded"),w/"G0/rib",w/"G1/package",HERE)):
        test=Path("/usr/bin/test")
        if not test.is_file():
            test=Path(shutil.which("test"))
        obs=invoke(test,cwd,["!","-e",str(location)],out/"isolation"/str(i),boxed=True)
        require(obs==(0,b"",b""),"sandbox visibility")
    save(out/"inputs.json",manifest)
    return cwd


def streams(p):
    return load(p/"exit.json")["code"],(p/"stdout").read_bytes(),(p/"stderr").read_bytes()


def rust_evidence(w,root,gate_root,solution):
    """Use G0's real import, seal and next. Keep G0's parity-only result visible."""
    root.mkdir()
    cwd=root/"oracle"
    materialize(w,cwd)
    work=cwd/"work"
    art=work/"artifacts"
    def call(key,args,code=0):
        obs=invoke(w/"G0/rib",cwd,["--json",*args],root/"raw"/key)
        require(obs[0]==code,f"{key}: {obs[0]} {obs[2][:250]!r}")
        return envelope(obs)["data"]
    call("init",INIT)
    save(cwd/"review.json",dict(files=["src/catalog.rs","src/main.rs"],
         benefit="check a local skill",goal="preserve reviewed bytes",
         features=[["show","read skill","src/main.rs","UTF-8","verified","reference capture",
                    "other resources","keep Rust","slice"]]))
    call("assessment",["assess","work","--review","review.json"])
    contract=dict(schema_version=1,slice="skill",policy="exact",properties=["SHOW"],
                  cases=[dict(id="reviewed",property="SHOW",origin="fixture",seed=None)],excluded=[])
    save(art/"contracts.json",contract)
    (art/"contract.md").write_text("SHOW one public skill, exact envelope bytes.\n")
    (art/"plan.md").write_text("Compare show at the CLI. Run verify and roll back to G0.\n")
    (work/"fixtures/reviewed").write_bytes(b"")
    call("missing",["next","work"])
    obs=gate_root/"observations"
    a=streams(obs/"G0")
    b=streams(obs/"mutation")
    c=streams(obs/"repair")
    skill=load(gate_root/"passed.json")["case"]
    args=["--json","show",skill]
    for name,left,right,code in [("mismatch",a,b,4),("common-wrong",b,b,0),
                                 ("nonzero",a,(1,c[1],b""),4),("repair",a,c,0)]:
        run=work/"captures"/name
        capture(run/"source/reviewed",left)
        capture(run/"target/reviewed",right)
        save(run/"tools.json",dict(schema_version=1,runtime="external evaluator",
             source=["mutation" if left==b else "G0",*args],
             target=["mutation" if right==b else "exit-control" if code else "G1",*args],
             blood=PIN,environment={}))
        (work/"blood/main.blood").write_bytes((solution/("mutation.blood" if right==b else "main.blood")).read_bytes())
        call("baseline-"+name,["baseline","work","--run",name])
        call("import-"+name,["import","work","--run",name])
        call("verify-"+name,["verify","work"],code)
        call(name,["next","work"])
    call("status",["status","work"])
    call("report",["report","work"])
    for change in ("missing-case","policy","empty","substitution","stale"):
        paths={"missing-case":work/"captures/repair/target/reviewed/stdout",
               "policy":art/"contracts.json","empty":art/"evidence.json",
               "substitution":work/"blood/main.blood","stale":cwd/"subject/src/main.rs"}
        p=paths[change]
        saved=p.read_bytes()
        if change=="missing-case":
            p.unlink()
        elif change=="empty":
            save(p,dict(schema_version=1))
        elif change=="policy":
            save(p,{**contract,"policy":"lf"})
        else:
            p.write_bytes(saved+b"\n")
        call(change,["next","work"])
        p.write_bytes(saved)


def review_second(w,room,output):
    """G1 reviews new G2 captures. Keep the original authored handoff untouched."""
    require(files(room)==load(room.parent/"inputs.json"),"handoff changed")
    output.mkdir()
    cwd=output/"review"
    shutil.copytree(room,cwd)
    require(sha(cwd/"rib")==sha(w/"G1/rib"),"different guide")
    args=["--json","show","rib-ownership"]
    probe=output/"external"
    materialize(w,probe,TINY)
    left=invoke(w/"G0/rib",probe,args,output/"G0")
    require(left==(0,contract_bytes(w,args[-1]),b""),"independent contract")
    for label,path,expected in [("mutated",w/"G1/mutant","repair"),("second",w/"G2/rib","review")]:
        answer=invoke(path,probe,args,output/label,boxed=True)
        attach(cwd,left,left,answer,sha(path))
        raw=invoke(cwd/"rib",cwd,["--json","next","work"],output/(label+"-action"),boxed=True)
        require(envelope(raw)["data"]["next"]==expected,"G1 evidence review")

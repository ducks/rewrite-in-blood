"""Installed CLI tests. Static subprocesses run without source runtimes."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import tomllib

root = Path.cwd()
work = Path(tempfile.mkdtemp(prefix="crossmatch-"))
binary = work / "rib"
shutil.copy2(os.environ.get("BIN", "target/debug/rewrite-in-blood"), binary)
os.chdir(work)
print(work, flush=True)


def cli(*args, code=0, live=False):
    env = dict(os.environ, TMPDIR=str(work)) if live else {"PATH": "", "NO_COLOR": "1"}
    p = subprocess.run([binary, "--json", *args], env=env, capture_output=True, timeout=300)
    assert p.returncode == code, (args, p.returncode, p.stderr[:500])
    return json.loads(p.stderr if code else p.stdout)["data"]


def analyze(src, dest, *args):
    return cli("analyze", src, "--output", dest, *args)


def model(d):
    return json.loads((Path(d)/"analysis.json").read_text())["model"]


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


source = root / "examples/rust-dispatch"
app = Path("orders ü")
shutil.copytree(source, app)
summary = analyze(app, "original")
best = "rules::dispatch"
assert summary["candidates"][0]["id"] == best
assert summary["candidates"][0]["test_references"] == 1
print("Pilot", best, summary["candidates"][0]["decision"])
why = cli("explain", "original", "stamp")
print("Retain", why["effects"])
assert why["effects"]["clock"] == ["stamp", "timestamp", "main.rs:6 Clock::now"]
assert ["audit::even", "audit::odd"] in why["groups"] or ["audit::even","audit::odd"] in model("original")["groups"]
assert "digraph" in cli("graph", "original", "--focus", "stamp")
assert cli("graph", "original", "--focus", "stamp", "--format", "json")["edges"]
cli("plan", "original", "--candidate", best, "--output", "port")
cli("validate", "port")
print(cli("next", "port")["next"])
assert cli("next", "port")["next"].startswith("characterize")
assert tomllib.loads(Path("port/.arf/roadmap.arf").read_text())["status"] == "draft"
assert cli("plan","original","--candidate","stamp","--output","retained")["decision"] == "retain"
assert "unknown" in cli("plan", "original", "--candidate", "absent", "--output", "skip", code=5)["message"]
cli("example", "run", "rust-dispatch", "--output", "no-tools", code=3)
if "native" in sys.argv:
    r = cli("example","run","rust-dispatch","--output","native",live=True)
    print("Fresh",r["negative"],r["repaired"]["matched"])
    assert r["negative"]["property"] == "FIFO" and r["repaired"]["matched"] == 4
    assert cli("verify","native")["summary"]["matched"] == 4
    cli("verify","native","--history","negative",code=4)
    assert Path("native/artifacts/selection.json").exists()

    # Require a fresh, exact compatibility record before promoting this lead.
    cli("corpus","run","top","--output","observed",live=True)
    record=cli("compatibility","show","top.ORDER","--run","observed")
    observation=record["history"][0]
    req={k:record[k] for k in ("capability","domain","operation","revision")}
    req.update(policy="exact",version=observation["compiler"]["version"],
               compiler=observation["compiler"]["sha256"],platform=observation["platform"])
    paired=Path("paired")
    paired.mkdir()
    file=paired/"lib.rs"
    file.write_text("pub fn ascii(count: u32) -> bool { count > 0 }\npub fn unicode(count: u32) -> bool { count > 0 }\n")
    notes=[dict(id=name,sha256=digest(file),reason="caller needs ranking before filtering",
                require=dict(req,domain=domain)) for name,domain in
           [("ascii",record["domain"]),("unicode","Unicode ordering")]]
    def annotate():
        Path("notes.json").write_text(json.dumps(dict(schema_version=1,annotations=notes)))
    annotate()
    flags=["--annotations","notes.json"]
    unchecked=analyze(paired,"unchecked",*flags)
    assert all(row["decision"]=="investigate" for row in unchecked["candidates"])
    checked=analyze(paired,"checked",*flags,"--run","observed")
    assert [(row["id"],row["decision"]) for row in checked["candidates"]]==[
        ("ascii","ready to characterize"),("unicode","investigate")]
    assert cli("impact","unchecked","checked")["registry_changed"]
    notes[0]["require"]["version"]="another build"
    annotate()
    assert cli("analyze",paired,"--output","version",*flags,"--run","observed")["candidates"][0]["decision"]=="investigate"
    file.write_text(file.read_text()+"// changed")
    assert "stale annotation" in str(analyze(paired,"annotation-change",*flags)["coverage_gaps"])
    Path("observed/target/tie/stdout").write_text("changed")
    assert "stale or missing" in str(analyze(paired,"stale-registry","--run","observed")["coverage_gaps"])

rules = app / "rules.rs"
old = rules.read_text()
rules.write_text(old.replace("if a <=", "let _ = super::stamp(); if a <="))
analyze(app, "clock")
assert "clock" in cli("impact", "original","clock")["effect_paths"][best]
assert "stale" in cli("next", "port")["next"]
cli("plan","original","--candidate",best,"--output","stale",code=5)
rules.write_text(old)
main = app/"main.rs"
original = main.read_text()
main.write_text(original+'\npub fn unicode(label: &str) { let order = dispatch(1,2); }\n')
analyze(app,"caller")
assert "callers" in cli("impact","original","caller")["changes"][best]
main.write_text(original)
audit = app/"audit.rs"
audit.write_text(audit.read_text().replace("n == 0","n == 1"))
analyze(app,"unrelated")
impact = cli("impact","original","unrelated")
assert impact["source_changed"] and best not in impact["changes"]
analyze(app,"config","--configuration","alternate")
assert cli("impact","unrelated","config")["confounded"]
rules.write_text("// note\n"+old)
analyze(app,"comments")
assert not cli("impact","unrelated","comments")["changes"]
print("Impact checks passed")
if "demo" in sys.argv:
    sys.exit(0)

golden = {
    "rust": {("run", "first::open", 4)},
    "python": {("app::audit", "time::time", 7), ("app::run","logic::score",5),
               ("app::local","app::open",13), ("app::test_run","app::run",18)},
    "go": {("Queue::Run","lib::Score",7), ("Stamp","time::Now",8),
           ("main","Stamp",10), ("TestStamp","Stamp",2)}
}
for lang, expected in golden.items():
    analyze(root/"tests/cross"/lang,lang)
    facts=model(lang)["symbols"]
    edges=[(k,e) for k,v in facts.items() for e in v["refs"] if e["kind"]=="call"]
    found={(k,e["target"],e["line"]) for k,e in edges if e["certainty"]=="exact"}
    print(lang,len(expected),len(found),len(expected-found),len(found-expected),
          sum(e["certainty"]!="exact" for _,e in edges))
    assert expected == found, (expected,found)
    assert any(e["certainty"]=="unresolved" for _,e in edges)
    assert not any(e["effect"] for _,e in edges if "open" in e["target"])
assert model("rust")["gaps"]
assert "app::Queue::submit" in model("python")["symbols"]
assert cli("explain","go","main")["effects"]["concurrency"]
cli("analyze",source,"--goal","replace-dependency","--output","no-dep",code=5)
assert analyze(source,"dep","--goal","replace-dependency","--dependency","std")["candidates"]
assert analyze(source,"preserve","--goal","preserve-behavior","--operation","stamp")["candidates"][0]["id"]=="stamp"
assert not analyze(source,"partial","--max-files","0")["candidates"]
assert analyze(source,"bounded","--max-edges","1")["coverage_gaps"]
assert analyze(source,"byte","--max-bytes","4")["coverage_gaps"]
assert analyze(source,"relocated")["digest"]==summary["digest"]
cli("analyze",app,"--output",app/"nested",code=5)
cli("analyze",app,"--output","port",code=5)
Path("alias").symlink_to(app)
cli("analyze",app,"--output","alias/new",code=5)
cli("analyze",app,"--output","port/../traversal",code=5)
sentinel=Path("inputs")
sentinel.mkdir()
(sentinel/"build.rs").write_text('fn main(){std::fs::write("RAN","").unwrap();}')
(sentinel/"trap.py").write_text('open("RAN","w")\n')
(sentinel/"trap.go").write_text('package trap\n//go:build custom\n//go:generate touch RAN\n')
(sentinel/"bad.rs").write_text("fn broken(")
(sentinel/"dynamic.js").write_text("hey")
(sentinel/"vendor").mkdir()
(sentinel/"external").symlink_to(source)
(sentinel/'a"b.py').write_text('def get(): return 3')
gaps=analyze(sentinel,"hostile")
assert gaps["excluded"] and len(gaps["coverage_gaps"])>=5
assert '\\"' in cli("graph","hostile","--focus",'a"b::get')
assert not (sentinel/"RAN").exists() and not Path("RAN").exists()
for name in ["top","ranks","dns"]:
    analyze(root/"corpus"/name/"source",name,"--explore")
    operation={"top":"top","dns":"normalized","ranks":"ranks"}[name]
    result=cli("explain",name,"original::"+operation)
    assert result["compatibility"]
    print(name,result["decision"])
start=time.monotonic()
own=analyze(root/"src","self")
print("Self",own["files"],own["symbols"],own["candidates"][:1],round(time.monotonic()-start,3))

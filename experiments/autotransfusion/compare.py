"""Pairwise observations are separate from independent contract results."""
import itertools
import json
from lab import (PUBLIC, SCOPE, check_context, digest, envelope, files, frozen,
                 invoke, load, materialize, require, save, sha, streams)

GENS=("G0","G1","G2")
ACTIONS={"missing":"baseline","mismatch":"repair","nonzero":"repair","repair":"review",
         "common-wrong":"conflict","status":"review","substitution":"stale",
         "empty":"stale","missing-case":"incomplete","policy":"stale","stale":"stale"}
NORMAL={"capture source observations":"baseline","repair first":"repair",
        "review exclusions":"review","stale or incomplete evidence: missing regular":"incomplete",
        "stale":"stale"}


def classify(values,correct):
    a,b,c=values
    if "unavailable" in values:
        return "missing feature"
    if "failed" in values:
        return "execution failure"
    if "unknown" in values:
        return "inconclusive"
    if a==b==c:
        return "preserved" if all(correct) else "inherited contract failure"
    if a==b:
        return "new G2 drift"
    if a==c:
        return "G1-only regression"
    if b==c:
        return "shared divergence"
    return "three-way drift"


def action(s):
    return next((v for k,v in NORMAL.items() if s.startswith(k)),s)


def generate(w,out,bins):
    """Fresh skills chosen after builds. Only the evaluator holds the expected bodies."""
    import secrets
    skills=load(w/"G0/source/skills.json")["skills"]
    selection=secrets.SystemRandom().sample([s["name"] for s in skills],4)
    save(out/"generated.json",selection)
    rows=[]
    for g,exe in zip(GENS,bins):
        d=out/(g+" generated")
        materialize(w,d,"fn check() {}\n")
        for key in selection:
            raw=invoke(exe,d,["--json","show",key],out/"fresh"/g/key,boxed=g!="G0")
            doc=envelope(raw)
            require(doc["kind"]=="show" and doc["data"]==(w/"G0/source/skills"/key/"SKILL.md").read_text(),"fresh skill")
    for key in selection:
        rows.append((key,[out/"fresh"/g/key for g in GENS]))
    return rows


def compare(w,out,bins):
    out.mkdir()
    ref=w/"G0/reference"
    require(sha(bins[0])==load(ref/"predictions.json")["binary"],"reference changed")
    for i in (1,2):
        proof=load(w/f"gate{i}/passed.json")
        require(proof["source"]==frozen(w)["rust_digest"] and proof["executable"]==sha(bins[i]),"gate binding")
    require(load(w/"smoke/passed.json")["executable"]==sha(bins[2]),"missing G2 smoke")
    roots=[w/"oracle/raw",w/"gate1/raw",w/"gate2/raw"]
    records=[]
    def add(key,values,correct,raw=None):
        pairs={GENS[i]+"-"+GENS[j]:values[i]==values[j] for i,j in itertools.combinations(range(3),2)}
        classification=classify(values,correct)
        records.append(dict(case=key,values=values,agreement=pairs,correct=correct,
                            classification=classification,raw=raw))
    for key in PUBLIC:
        dirs=[ref/key,roots[1]/key,roots[2]/key]
        obs=[streams(p) for p in dirs]
        docs=[envelope(x) for x in obs]
        codes=[x[0] for x in obs]
        expected=dict(collision=5,invalid=2,unknown=2).get(key,0)
        correct=[c==expected for c in codes]
        fingerprints=[digest(o+b"\0"+e) for _,o,e in obs]
        if key=="context":
            for d in docs:
                check_context(d["data"])
        if key=="help":
            correct=[v and "Usage:" in doc["data"] and "context" in doc["data"] for v,doc in zip(correct,docs)]
        elif key=="init":
            for d in docs:
                d["data"]["created"]="<workspace>"
            correct=[ok and doc["data"]["draft"] for ok,doc in zip(correct,docs)]
        elif key in ("list","tree"):
            correct=[ok and d["data"]==load(w/"G0/source/skills.json") for ok,d in zip(correct,docs)]
        elif key in ("show","guide"):
            expected_body=(w/"G0/source"/("guides/rust.md" if key=="guide" else "skills/rib-verify/SKILL.md")).read_text()
            correct=[ok and d["data"]==expected_body for ok,d in zip(correct,docs)]
        values=[digest(json.dumps(v,sort_keys=True).encode()) for v in docs]
        add(key,values,correct,fingerprints)
    for key,expected in ACTIONS.items():
        values=[action(envelope(streams(r/key))["data"]["next"]) for r in roots]
        add(key,values,[v==expected for v in values])
    for name,want in [("verify-failure",4),("verify",0)]:
        values=[streams(roots[0]/("verify-mismatch" if want else "verify-repair"))[0]]
        values.extend(streams(r/name)[0] for r in roots[1:])
        add(name,values,[v==want for v in values])
    for key,dirs in generate(w,out,bins):
        add("fresh/"+key,[sha(p/"stdout") for p in dirs],[True]*3)
    require(records and all(all(r["correct"][1:]) for r in records),"candidate contract failure")
    require(all(r["correct"][0] for r in records if r["case"]!="common-wrong"),"unexpected G0 failure")
    inventory=load(ref/"invocations.json")
    coverage={}
    for name in sorted(set(SCOPE["native_targets"])|set(SCOPE["outside_native"])):
        coverage[name]=dict(invocations=[k for k in inventory if k.split(" ")[0]==name],
            G0="reference exercised" if name in SCOPE["native_targets"] or name in ("analyze","explain","assess","baseline","import") else "inventory only",
            descendants="native subset" if name in SCOPE["native_targets"] else "unimplemented",
            boundary=SCOPE["native_targets"].get(name,"outside subset"))
    save(out/"coverage.json",coverage)
    totals={pair:sum(r["agreement"][pair] for r in records) for pair in records[0]["agreement"]}
    result=dict(schema_version=1,slug="autotransfusion",origin="external comparison",
                generations=dict(zip(GENS,map(sha,bins))),rust_source=frozen(w)["rust_digest"],
                public_families=len(coverage),subsets=len(SCOPE["native_targets"]),
                agreement=totals,independent={g:sum(r["correct"][i] for r in records) for i,g in enumerate(GENS)},
                denominator=len(records),cases=records,token_cost=None,authoring_cost=None)
    save(out/"summary.json",result)
    print(result["denominator"],totals,result["independent"])
    print([(r["case"],r["classification"]) for r in records if r["classification"]!="preserved"])

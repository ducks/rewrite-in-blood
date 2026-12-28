use super::*;
use graph::{Slice, slice};

pub(super) fn attach(
    m: &mut Model,
    annotations: Option<PathBuf>,
    runs: Vec<PathBuf>,
) -> Result<()> {
    if let Some(p) = annotations {
        let data = get(
            p.parent().unwrap_or(Path::new(".")),
            p.file_name()
                .and_then(|v| v.to_str())
                .context("annotation filename")?,
        )?;
        for note in data["annotations"]
            .as_array()
            .context("expected annotations")?
        {
            let id = string(note, "id")?;
            string(note, "reason")?;
            if m.symbols
                .get(id)
                .is_none_or(|s| note["sha256"] != m.files[&s.path])
            {
                m.gap(id, "stale annotation");
                continue;
            }
            ensure!(
                m.notes.insert(id.into(), note.clone()).is_none(),
                "duplicate annotation"
            );
        }
    }
    let entries = match donor::registry(donor::Lookup::List, runs) {
        Ok(records) => records,
        Err(_) => {
            m.gap(
                "registry",
                "stale or missing observations; compatibility unresolved",
            );
            donor::registry(donor::Lookup::List, vec![])?
        }
    };
    for mut record in entries.as_array().unwrap().clone() {
        let id = string(&record, "capability")?.to_string();
        let mut observations = vec![];
        for item in record["history"].as_array().unwrap() {
            observations.push(json!({"version":item["compiler"]["version"],"compiler":item["compiler"]["sha256"],"platform":item["platform"],"outcome":item["outcome"]}));
        }
        observations.sort_by_key(|v| v.to_string());
        record["history"] = json!(observations);
        record["policy"] = json!("exact");
        record["source_sha256"] = json!(hash(asset(&format!(
            "corpus/{}/source/original.rs",
            string(&record, "specimen")?
        ))?));
        m.registry.insert(id, record);
    }
    Ok(())
}
fn roots(m: &Model, id: &str) -> Result<Vec<String>> {
    if let Some(module) = id.strip_prefix("module:") {
        let members = m
            .symbols
            .iter()
            .filter(|(_, s)| s.module == module && !s.test && s.kind == "function")
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>();
        ensure!(!members.is_empty(), "unknown module");
        return Ok(members);
    }
    ensure!(m.symbols.contains_key(id), "unknown candidate {id}");
    Ok(vec![id.to_string()])
}
// An annotation states a caller requirement. The registry supplies the observations.
fn matches_requirement(m: &Model, req: &Value) -> bool {
    let Some(record) = req["capability"]
        .as_str()
        .and_then(|key| m.registry.get(key))
    else {
        return false;
    };
    record["conflict"] == false
        && ["operation", "domain", "revision", "policy"]
            .iter()
            .all(|k| record[*k] == req[*k])
        && record["history"].as_array().is_some_and(|rows| {
            rows.iter().any(|row| {
                row["outcome"] == "matches_tested_cases"
                    && ["platform", "version", "compiler"]
                        .iter()
                        .all(|k| row[*k] == req[*k])
            })
        })
}
fn requirements<'a>(m: &'a Model, r: &Slice) -> Vec<&'a Value> {
    r.moved
        .iter()
        .chain(&r.keep)
        .filter_map(|key| m.notes.get(key))
        .filter_map(|note| note.get("require"))
        .collect()
}
fn compatibility(m: &Model, r: &Slice) -> Vec<Value> {
    let mut out = vec![];
    for req in requirements(m, r) {
        let record = req["capability"].as_str().and_then(|k| m.registry.get(k));
        out.push(
            json!({"requirement":req,"record":record,"applicable":r.unknown.is_empty() && matches_requirement(m,req)}),
        );
    }
    for id in &r.moved {
        let s = &m.symbols[id];
        for record in m.registry.values() {
            if m.files
                .get(&s.path)
                .is_some_and(|v| record["source_sha256"] == *v)
            {
                out.push(json!({"record":record,"basis":"identical extracted source; review actual caller domain","applicable":false}));
            }
        }
    }
    out
}
fn decision(m: &Model, id: &str, r: &Slice) -> (&'static str, &'static str) {
    if r.moved
        .iter()
        .map(|s| s.as_str())
        .chain(std::iter::once(id))
        .any(|n| {
            m.notes
                .get(n)
                .is_some_and(|note| note.get("retain").is_some())
        })
    {
        return ("retain", "human retention requirement");
    }
    if !r.effects.is_empty() {
        return ("retain", "effect crosses the proposed boundary");
    }
    if !r.unknown.is_empty() {
        return ("investigate", "unresolved operations require review");
    }
    if requirements(m, r)
        .into_iter()
        .any(|req| !matches_requirement(m, req))
    {
        return (
            "investigate",
            "missing exact operation, version, domain or platform evidence",
        );
    }
    if !m.gaps.is_empty() {
        return ("investigate", "partial coverage");
    }
    (
        "ready to characterize",
        "bounded caller operation, no effects observed in analyzed scope",
    )
}
fn rank(m: &Model) -> Result<Vec<Value>> {
    let scope = m.objective();
    let mut ids = vec![];
    for group in &m.groups {
        let mut best = None;
        for id in group {
            let s = &m.symbols[id];
            if s.kind != "function" || s.test {
                continue;
            }
            if scope.operation.as_ref().is_some_and(|x| x != id) {
                continue;
            }
            if best.is_none() || s.public {
                best = Some(id.clone())
            }
        }
        if let Some(id) = best {
            ids.push(id);
        }
    }
    if scope.operation.is_none() {
        let mut modules = Map::new();
        for s in m
            .symbols
            .values()
            .filter(|s| s.kind == "function" && !s.test && !s.module.is_empty())
        {
            *modules.entry(&s.module).or_insert(0) += 1;
        }
        ids.extend(
            modules
                .into_iter()
                .filter(|(_, n)| *n > 1)
                .map(|(p, _)| format!("module:{p}")),
        );
    }
    if let Some(op) = &scope.operation {
        ensure!(!ids.is_empty(), "operation {op} not found");
    }
    let mut rows = vec![];
    for id in ids {
        let root = roots(m, &id)?;
        let r = slice(m, &root);
        let s = &m.symbols[&root[0]];
        let forced = scope.operation.is_some()
            || scope.explore
            || m.notes.get(&id).is_some_and(|n| n["entry"] == true);
        if !forced
            && scope.dependency.is_none()
            && r.keep.is_empty()
            && (!s.public || !r.tests.is_empty() || r.moved.len() > 1)
        {
            continue;
        }
        if let Some(dep) = &scope.dependency
            && !r.refs.iter().any(|(_, e)| {
                e.target == *dep
                    || e.target.starts_with(&format!("{dep}::"))
                    || e.target.starts_with(&format!("{dep}/"))
            })
        {
            continue;
        }
        let (status, why) = decision(m, &id, &r);
        let key = (
            match status {
                "ready to characterize" => 0,
                "investigate" => 1,
                _ => 2,
            },
            r.keep.is_empty(),
            r.unknown.len(),
            r.effects.len(),
            r.moved.len(),
            s.signature.matches(',').count(),
            requirements(m, &r).is_empty(),
            r.tests.is_empty(),
            id.clone(),
        );
        rows.push((
            key,
            r.moved,
            json!({
                "id": id,
                "decision": status,
                "reason": why,
                "callers": r.keep.len(),
                "unknown": r.unknown.len(),
                "effects": r.effects.keys().collect::<Vec<_>>(),
                "test_references": r.tests.len(),
                "location": format!("{}:{}",s.path,s.line),
            }),
        ));
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    let mut seen = Set::new();
    Ok(rows
        .into_iter()
        .filter(|(_, closure, _)| seen.insert(closure.clone()))
        .map(|(_, _, row)| row)
        .collect())
}
pub(super) fn listing(m: &Model, limit: usize) -> Result<Value> {
    let mut rows = rank(m)?;
    let total = rows.len();
    let dep = m.objective().dependency.as_ref();
    let imports = m
        .imports
        .iter()
        .flat_map(|(path, map)| map.values().map(move |v| (path, v)))
        .filter(|(_, v)| dep.is_some_and(|d| *v == d || v.starts_with(&format!("{d}::"))))
        .collect::<Vec<_>>();
    rows.truncate(limit);
    Ok(json!({
        "objective": m.objective(),
        "digest": digest(m)?,
        "files": m.files.len(),
        "symbols": m.symbols.len(),
        "coverage_gaps": m.gaps,
        "excluded": m.excluded,
        "total": total,
        "dependency_imports": imports,
        "removal_established": false,
        "candidates": rows,
        "next": if total==0{"investigate: identify an actual caller and capture one input"}else{"explain a candidate before planning"},
        "cutover": false,
    }))
}
pub(super) fn explain(m: &Model, id: &str) -> Result<Value> {
    let root = roots(m, id)?;
    let r = slice(m, &root);
    let (decision, reason) = decision(m, id, &r);
    let ranked = rank(m)?;
    let bridge = root
        .iter()
        .map(|name| &m.symbols[name].signature)
        .collect::<Vec<_>>();
    let groups = m
        .groups
        .iter()
        .filter(|g| g.iter().any(|x| r.moved.contains(x)))
        .collect::<Vec<_>>();
    let declarations = r
        .moved
        .iter()
        .map(|key| {
            let s = &m.symbols[key];
            (
                key,
                json!({
                    "path":s.path, "line":s.line, "end":s.end, "kind":s.kind,
                    "signature":s.signature, "public":s.public, "body":s.body
                }),
            )
        })
        .collect::<Map<_, _>>();
    let callers = r.keep.iter().map(|key|{
        let s=&m.symbols[key];
        let calls=s.refs.iter().filter(|e|r.moved.contains(&e.target)).collect::<Vec<_>>();
        json!({"id":key,"path":s.path,"signature":s.signature,"requirements":m.notes.get(key),"calls":calls})
    }).collect::<Vec<_>>();
    let mut retained = Set::new();
    for (_, edge) in &r.refs {
        if !edge.target.is_empty() && !m.symbols.contains_key(&edge.target) {
            retained.insert(&edge.target);
        }
    }
    let proposal = if r.effects.contains_key("clock") {
        "Proposed refactor: capture a clock baseline, pass a timestamp from the retained caller and compare boundary times."
    } else {
        "Capture a normal input and an ordering or error boundary. Review values, ownership, mutation, callbacks, cleanup, state, encoding, status and output bytes."
    };
    let position = ranked.iter().position(|x| x["id"] == id).map(|i| i + 1);
    let alternative = ranked.iter().find(|x| x["id"] != id);
    Ok(json!({
        "objective":m.objective(),"id":id,"decision":decision,"reason":reason,
        "declarations":declarations,"retained_operations":retained,
        "move":r.moved,"keep":r.keep,"bridge":bridge,"investigate":r.unknown,"groups":groups,
        "effects":r.effects,"direct_effects":r.direct,"references":r.refs,"test_references":r.tests,
        "compatibility":compatibility(m,&r),"callers":callers,"caller_requirements":m.notes.get(id),
        "coverage_gaps":m.gaps,"excluded":m.excluded,"position":position,"alternative":alternative,
        "ranking":"eligibility, caller, unknowns, effects, closure size, signature complexity, applicable evidence, test references, stable ID; equivalent closures coalesced",
        "next":proposal,"unknowns_to_review":["serialization and errors","ownership, cleanup and mutation","callbacks and state","environment and ordering"],
        "cutover":false
    }))
}
pub(super) fn graph_view(m: &Model, id: &str, dot: bool) -> Result<Value> {
    let r = slice(m, &roots(m, id)?);
    let mut edges = Set::new();
    for (from, e) in r.refs {
        if from != id
            && !r.effects.values().any(|path| path.contains(&from))
            && !r.keep.contains(&from)
            && e.certainty == "exact"
            && !id.starts_with("module:")
        {
            continue;
        }
        let to = if e.target.is_empty() {
            e.name
        } else {
            e.target
        };
        edges.insert((from, to, e.certainty));
    }
    for caller in &r.keep {
        for e in &m.symbols[caller].refs {
            if r.moved.contains(&e.target) {
                edges.insert((caller.clone(), e.target.clone(), e.certainty.clone()));
            }
        }
    }
    if !dot {
        return Ok(json!({"objective":m.objective(),"focus":id,"edges":edges,"effects":r.effects}));
    }
    let mut out = format!(
        "digraph migration {{\n label={};\n {};\n",
        json!(m.objective().goal),
        json!(id)
    );
    for (a, b, c) in edges {
        out += &format!(" {} -> {} [label={}];\n", json!(a), json!(b), json!(c));
    }
    Ok(json!(out + "}"))
}
pub(super) fn plan(dir: &Path, id: &str, out: &Path) -> Result<Value> {
    let m = load(dir)?;
    ensure!(m.parser == POLICY, "stale parser, rescan before planning");
    let root = PathBuf::from(string(&get(dir, "local.json")?, "root")?);
    ensure!(root.canonicalize()? == root, "invalid source mapping");
    bounds(&root, out)?;
    let latest = scan(&root, m.objective().clone())?;
    ensure!(
        latest.files == m.files
            && latest.excluded == m.excluded
            && digest(&latest.symbols)? == digest(&m.symbols)?
            && latest.gaps.is_subset(&m.gaps),
        "stale source or scope, rescan before planning"
    );
    let info = explain(&m, id)?;
    let names = roots(&m, id)?;
    let first = &m.symbols[&names[0]];
    ensure!(
        first.kind == "function" && !first.test,
        "select a production operation"
    );
    let paths = info["move"]
        .as_array()
        .unwrap()
        .iter()
        .chain(info["keep"].as_array().unwrap())
        .map(|x| m.symbols[x.as_str().unwrap()].path.clone())
        .collect::<Set<_>>();
    ensure!(paths.len() <= 128, "select a narrower component");
    ensure!(
        serde_json::to_vec_pretty(&info)?.len() < 800000,
        "boundary report too large; select a narrower component"
    );
    init(&root, out, &first.lang, "port-one-slice")?;
    let decision = match info["decision"].as_str() {
        Some("ready to characterize") => "extract",
        Some("retain") => "retain",
        _ => "investigate",
    };
    let comp = json!({"schema_version":1,"decision":decision,"goal":m.objective().goal,"judgments":[info],"blockers":info["investigate"],"snapshot":digest(&m)?});
    put(
        out,
        "artifacts/analysis-scope.json",
        json!({"schema_version":1,"scope":m.objective(),"files":digest(&m.files)?,"excluded":digest(&m.excluded)?}),
    )?;
    put(
        out,
        INV,
        json!({"schema_version":1,"observations":snapshot(&root,&paths.into_iter().collect::<Vec<_>>())?,"compatibility":hash(comp.to_string())}),
    )?;
    put(out, COMP, comp)?;
    put(
        out,
        "artifacts/selection.json",
        json!({"schema_version":1,"candidate":id,"analysis":digest(&m)?,"facts":info}),
    )?;
    write(
        out,
        "artifacts/plan.md",
        format!(
            r#"# Draft migration experiment

Source snapshot {}

## Observed boundary and review flags

```json
{info:#}
```

## Proposed checks for {id}

1. Review the {} entry point, prerequisites, exact build flags and data adapters with the caller.
   Capture normal, empty, equal and invalid inputs twice. Confirm ordering, state, errors,
   exact streams and file presence. Preserve intentional differences and the reviewer's reasons.
2. Write artifacts/contracts.json and save raw captures under captures/original/source.
   Review tools.json before running `rewrite-in-blood baseline . --run original`.
3. Consult rib-port and the pinned language guide. Isolate the proposed slice.
   Run `blood test`, `blood check`, `blood lint` and `blood build` in the reviewed package.
4. Compare each side to a manual expectation. Reverse a tie or error branch as a negative
   control. Restore behavior, import the repaired captures and run `rewrite-in-blood verify .`.
5. Keep the original caller available for rollback. No cutover is authorized.
"#,
            digest(&m)?,
            first.lang
        ),
    )?;
    let mut steps = vec![];
    for (i, g) in info["groups"].as_array().unwrap().iter().enumerate() {
        let mut task = toml::from_str::<toml::Value>(content("templates/migration.arf")?)?;
        let summary = format!("Characterize {g}");
        task["context"]["scope"] = toml::Value::Array(vec![toml::Value::String(g.to_string())]);
        task["context"]["open_questions"] = toml::Value::Array(vec![toml::Value::String(
            "Which caller contracts, effects and unknown calls need a baseline?".into(),
        )]);
        task["what"] = toml::Value::String(summary.clone());
        task["why"] = toml::Value::String(m.objective().goal.clone());
        let key = if i == 0 {
            "migration".into()
        } else {
            format!("slice-{i}")
        };
        write(
            out,
            &format!(".arf/specs/{key}.arf"),
            toml::to_string(&task)?,
        )?;
        let deps = if i == 0 { vec![] } else { vec![i] };
        steps.push(json!({"order":i+1,"spec":key,"summary":summary,"depends_on":deps}));
    }
    write(
        out,
        ".arf/roadmap.arf",
        toml::to_string(
            &json!({"schema_version":2,"status":"draft","what":"Characterize selected boundary","why":m.objective().goal,"steps":steps}),
        )?,
    )?;
    status(out)
}
pub(super) fn impact(a: &Model, b: &Model) -> Result<Value> {
    let mut changes = Map::new();
    let mut paths = Map::new();
    for id in a.symbols.keys().chain(b.symbols.keys()).collect::<Set<_>>() {
        let mut why = vec![];
        match (a.symbols.get(id), b.symbols.get(id)) {
            (None, _) => why.push("added"),
            (_, None) => why.push("removed"),
            (Some(x), Some(y)) => {
                if x.signature != y.signature || x.public != y.public {
                    why.push("signature")
                }
                if x.body != y.body {
                    why.push("body")
                }
                let left = slice(a, std::slice::from_ref(id));
                let right = slice(b, std::slice::from_ref(id));
                if left.keep.iter().any(|caller| {
                    a.symbols.get(caller).map(|s| &s.body) != b.symbols.get(caller).map(|s| &s.body)
                }) {
                    why.push("caller body")
                }
                if left.keep != right.keep {
                    why.push("callers")
                }
                if left.effects.keys().ne(right.effects.keys()) {
                    why.push("effects");
                    paths.insert(id, right.effects.clone());
                }
                let unresolved = |r: &Slice| {
                    r.refs
                        .iter()
                        .filter(|(_, e)| e.certainty != "exact")
                        .map(|(id, e)| (id.clone(), e.name.clone()))
                        .collect::<Set<_>>()
                };
                if unresolved(&left) != unresolved(&right) {
                    why.push("uncertainty")
                }
                if left.moved.iter().any(|p| {
                    p != id
                        && a.symbols.get(p).map(|v| &v.body) != b.symbols.get(p).map(|v| &v.body)
                }) {
                    why.push("dependency body")
                }
                if decision(a, id, &left) != decision(b, id, &right) {
                    why.push("recommendation")
                }
                if left.moved != right.moved {
                    why.push("closure")
                }
            }
        }
        if !why.is_empty() {
            changes.insert(id, why);
        }
    }
    Ok(json!({
        "objective": b.objective(),
        "changes": changes,
        "effect_paths": paths,
        "annotations_changed": a.notes!=b.notes,
        "registry_changed": a.registry!=b.registry,
        "confounded": a.parser!=b.parser||digest(a.objective())?!=digest(b.objective())?||a.manifests!=b.manifests,
        "source_changed": a.files!=b.files,
        "freshness": if digest(a)?==digest(b)?{"same snapshot"}else{"reassess changed snapshot, historical results retained; no execution inferred"},
    }))
}

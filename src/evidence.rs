use super::*;
use std::collections::{BTreeMap, BTreeSet};
#[derive(Deserialize)]
pub struct Contract {
    pub slice: String,
    pub cases: Vec<Case>,
    properties: BTreeSet<String>,
    policy: String,
    excluded: Vec<String>,
}
#[derive(Deserialize, Serialize)]
pub struct Case {
    pub id: String,
    property: String,
    origin: String,
    seed: Option<u64>,
}
fn id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}
pub fn contract(w: &Path) -> Result<Contract> {
    parse_contract(get(w, CONTRACT)?)
}
pub fn parse_contract(value: Value) -> Result<Contract> {
    ensure!(value["schema_version"] == 1, "invalid contract schema");
    let c: Contract = serde_json::from_value(value)?;
    ensure!(
        id(&c.slice) && !c.cases.is_empty() && c.cases.len() <= 128,
        "empty or invalid contract"
    );
    ensure!(
        matches!(c.policy.as_str(), "exact" | "json" | "lf" | "line-set"),
        "unsupported normalization {}",
        c.policy
    );
    let mut ids = BTreeSet::new();
    for case in &c.cases {
        ensure!(
            id(&case.id)
                && ids.insert(&case.id)
                && c.properties.contains(&case.property)
                && id(&case.property)
                && matches!(
                    (case.origin.as_str(), case.seed),
                    ("fixture", None) | ("generated", Some(_))
                ),
            "invalid case {}",
            case.id
        )
    }
    Ok(c)
}
fn tree(w: &Path, dir: &str, files: &mut BTreeMap<String, String>) -> Result<()> {
    ensure!(dir.len() < 512, "deep target");
    for entry in fs::read_dir(safe(w, dir)?)? {
        let e = entry?;
        let p = format!("{dir}/{}", e.file_name().to_str().context("target path")?);
        if e.file_type()?.is_dir() {
            tree(w, &p, files)?
        } else {
            ensure!(files.len() < 128, "too many target files");
            files.insert(p.clone(), hash(read(w, &p)?));
        }
    }
    Ok(())
}
pub fn target(w: &Path) -> Result<Value> {
    let mut files = BTreeMap::new();
    tree(w, "blood", &mut files)?;
    ensure!(
        files
            .keys()
            .any(|f| f.ends_with(".blood") && !f.ends_with("/package.blood")),
        "missing Blood implementation"
    );
    Ok(json!(files))
}
pub fn observe(w: &Path, dir: &str, input: &[u8]) -> Result<(Value, Vec<u8>, Vec<u8>)> {
    ensure!(
        read(w, &format!("{dir}/stdin"))? == input,
        "input differs at {dir}"
    );
    let exit = get(w, &format!("{dir}/exit.json"))?;
    ensure!(
        exit["termination"] == "exit" && exit["code"].as_u64().is_some_and(|i| i <= 255),
        "incomplete capture {dir}: {exit}"
    );
    let out = read(w, &format!("{dir}/stdout"))?;
    let err = read(w, &format!("{dir}/stderr"))?;
    ensure!(
        out.len() <= 65536 && err.len() <= 65536,
        "oversized stream {dir}"
    );
    Ok((
        json!({"path":dir,"stdout":hash(&out),"stderr":hash(&err),"exit":exit}),
        out,
        err,
    ))
}
fn normalize(policy: &str, data: &[u8]) -> Result<Vec<u8>> {
    Ok(match policy {
        "exact" => data.to_vec(),
        "json" => serde_json::to_vec(
            &serde_json::from_slice::<Value>(data).context("invalid JSON stdout")?,
        )?,
        "lf" => std::str::from_utf8(data)?
            .replace("\r\n", "\n")
            .into_bytes(),
        "line-set" => serde_json::to_vec(
            &std::str::from_utf8(data)?
                .split_terminator('\n')
                .collect::<BTreeSet<_>>(),
        )?,
        _ => bail!("unknown normalizer"),
    })
}
pub fn diff(stream: &str, a: &[u8], b: &[u8]) -> Option<Value> {
    if a == b {
        return None;
    }
    let i = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let excerpt = |v: &[u8]| {
        String::from_utf8_lossy(&v[i.saturating_sub(8)..v.len().min(i + 36)]).into_owned()
    };
    Some(
        json!({"field":stream,"byte":i,"source":excerpt(a),"target":excerpt(b),"source_byte":a.get(i),"target_byte":b.get(i)}),
    )
}
pub fn evaluate(w: &Path, run: &str, origin: &str) -> Result<Value> {
    ensure!(id(run), "invalid capture directory");
    let c = contract(w)?;
    let m = metadata(w)?;
    let inv = get(w, INV)?;
    let files: Vec<_> = inv["observations"]
        .as_object()
        .context("missing baseline inventory")?
        .keys()
        .cloned()
        .collect();
    ensure!(
        snapshot(Path::new(string(&m, "source")?), &files)? == inv["observations"],
        "stale source"
    );
    let base = format!("captures/{run}");
    let tools = get(w, &format!("{base}/tools.json"))?;
    ensure!(
        capture_compiler(string(&tools, "blood")?)?,
        "blocked: incompatible Blood identity {}",
        string(&tools, "blood")?
    );
    string(&tools, "runtime")?;
    for k in ["source", "target"] {
        ensure!(
            tools[k]
                .as_array()
                .is_some_and(|a| !a.is_empty() && a.iter().all(Value::is_string)),
            "missing argument vector {k}"
        )
    }
    ensure!(tools["environment"].is_object(), "missing environment");
    let mut cases = vec![];
    let mut matched = 0;
    let mut tested = BTreeSet::new();
    let mut failures = vec![];
    for case in &c.cases {
        let f = format!("fixtures/{}", case.id);
        let input = read(w, &f)?;
        let (a, out, err) = observe(w, &format!("{base}/source/{}", case.id), &input)?;
        let (b, out2, err2) = observe(w, &format!("{base}/target/{}", case.id), &input)?;
        let left = normalize(&c.policy, &out)?;
        let right = normalize(&c.policy, &out2)?;
        let normalized =
            json!({"source":diff("stdout",&out,&left),"target":diff("stdout",&out2,&right)});
        let difference=diff("stdout",&left,&right).or_else(||diff("stderr",&err,&err2)).or_else(||(a["exit"]["code"]!=b["exit"]["code"]).then(||json!({"field":"exit","source":a["exit"]["code"],"target":b["exit"]["code"]})));
        if let Some(d) = &difference {
            failures.push(json!({"case":case.id,"property":case.property,"difference":d,"source_exit":a["exit"]["code"],"target_exit":b["exit"]["code"],"input":f,"reproduce":format!("rewrite-in-blood verify . --history {run}")}))
        } else {
            matched += 1
        }
        tested.insert(case.property.clone());
        cases.push(json!({"case":case,"normalization":normalized,"fixture":f,"sha256":hash(input),"source":a,"target":b,"decision":if difference.is_none(){"match"}else{"mismatch"},"difference":difference}));
    }
    let summary = json!({"matched":matched,"total":cases.len(),"tested":tested,"untested":c.properties.difference(&tested).collect::<Vec<_>>(),"excluded":c.excluded,"failures":failures,"policy":c.policy,"origin":origin,"approved_changes":[],"native_tests":tools["tests"],"run":run});
    Ok(
        json!({"schema_version":1,"slice":c.slice,"summary":summary,"source":inv["observations"],"target":target(w)?,"tools":tools,"contract":hash(read(w,CONTRACT)?),"spec":hash(read(w,"artifacts/contract.md")?),"policy":hash(c.policy),"cases":cases}),
    )
}
pub fn seal(w: &Path, run: &str, origin: &str) -> Result<Value> {
    let v = evaluate(w, run, origin)?;
    {
        check_baseline(w)?;
        let old = get(w, "artifacts/baseline.json")?;
        let mut fresh = baseline(w, run, false)?;
        fresh["run"] = old["run"].clone();
        for (i, case) in fresh["cases"]
            .as_array_mut()
            .context("baseline cases")?
            .iter_mut()
            .enumerate()
        {
            case["observation"]["path"] = old["cases"][i]["observation"]["path"].clone();
        }
        ensure!(
            old == fresh,
            "source observations changed, review and seal a new baseline"
        );
    }
    let history = format!("artifacts/history/{run}.json");
    ensure!(
        !safe(w, &history)?.exists(),
        "run already sealed, use a fresh ID"
    );
    put(w, &history, v.clone())?;
    put(w, EVIDENCE, v.clone())?;
    Ok(v["summary"].clone())
}
pub fn recheck(w: &Path) -> Result<Value> {
    let old = get(w, EVIDENCE)?;
    let summary = &old["summary"];
    let run = string(summary, "run")?;
    let now = evaluate(w, run, string(summary, "origin")?)?;
    for key in [
        "target", "source", "policy", "tools", "contract", "spec", "cases", "summary",
    ] {
        ensure!(now[key] == old[key], "stale {key} evidence")
    }
    ensure!(
        now == old && get(w, &format!("artifacts/history/{run}.json"))? == now,
        "stale evidence record"
    );
    Ok(now["summary"].clone())
}
pub fn verify(w: &Path) -> Result<Value> {
    let v = recheck(w)?;
    check_baseline(w)?;
    ensure!(
        v["total"] == v["matched"],
        "mismatch in saved artifacts: {}",
        v["failures"]
    );
    Ok(json!({"mode":"saved captures only","summary":v}))
}

/// A baseline binds reviewed source runs before a target exists.
pub fn baseline(w: &Path, run: &str, save: bool) -> Result<Value> {
    ensure!(id(run), "invalid baseline ID");
    let c = contract(w)?;
    let base = format!("captures/{run}");
    let tools = get(w, &format!("{base}/tools.json"))?;
    let runtime = string(&tools, "runtime")?;
    ensure!(
        tools["source"]
            .as_array()
            .is_some_and(|a| !a.is_empty() && a.iter().all(Value::is_string))
            && tools["environment"].is_object(),
        "missing source invocation"
    );
    let inv = get(w, INV)?;
    let names = inv["observations"]
        .as_object()
        .context("missing observations")?
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    let m = metadata(w)?;
    ensure!(
        snapshot(Path::new(string(&m, "source")?), &names)? == inv["observations"],
        "stale baseline source"
    );
    let mut observations = vec![];
    for case in c.cases {
        let input = read(w, &format!("fixtures/{}", case.id))?;
        let (a, _, _) = observe(w, &format!("{base}/source/{}", case.id), &input)?;
        observations.push(json!({"case":case,"input":hash(input),"observation":a}));
    }
    let v = json!({"schema_version":1,"run":run,"runtime":runtime,"args":tools["source"],"environment":tools["environment"],"source":inv["observations"],"contract":hash(read(w,CONTRACT)?),"spec":hash(read(w,"artifacts/contract.md")?),"cases":observations});
    if save {
        let history = format!("artifacts/history/baseline-{}.json", hash(v.to_string()));
        put(w, &history, v.clone())?;
        put(w, "artifacts/baseline.json", v.clone())?
    }
    Ok(v)
}
pub fn check_baseline(w: &Path) -> Result<()> {
    let before = get(w, "artifacts/baseline.json")?;
    ensure!(
        baseline(w, string(&before, "run")?, false)? == before,
        "stale baseline"
    );
    Ok(())
}
pub fn historical(w: &Path, run: &str) -> Result<Value> {
    ensure!(id(run), "invalid history ID");
    let original = get(w, &format!("artifacts/history/{run}.json"))?;
    let mut v = evaluate(w, run, string(&original["summary"], "origin")?)?;
    // Target identity comes from the archived version. All streams are reread.
    v["target"] = original["target"].clone();
    ensure!(v == original, "stale historical captures");
    let s = &v["summary"];
    ensure!(
        s["matched"] == s["total"],
        "mismatch in historical captures: {}",
        s["failures"]
    );
    Ok(json!({"mode":"historical captures only, target not checked","summary":s}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalization_preserves_array_order() -> Result<()> {
        assert!(normalize("json", b"{").is_err());
        assert!(normalize("mystery", b"").is_err());
        assert_ne!(normalize("json", b"[1,2]")?, normalize("json", b"[2,1]")?);
        assert_eq!(normalize("lf", b"a\r\n")?, b"a\n");
        assert_ne!(normalize("exact", b"a\r\n")?, b"a\n");
        assert_eq!(
            normalize("line-set", b"a\nb")?,
            normalize("line-set", b"b\na\na")?
        );
        Ok(())
    }
}

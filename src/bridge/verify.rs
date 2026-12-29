use super::*;
use crate::evidence::{diff, observe};
pub(super) fn host() -> Result<String> {
    digest(&std::env::current_exe()?)
}
fn boundary(w: &Path) -> Result<Value> {
    let root = clean(w)?;
    let src = safe(&root, "source")?;
    for f in ["lib.rs", "main.rs"] {
        ensure!(
            read(&src, f)? == asset(&format!("examples/rust-lease/{f}"))?,
            "stale specimen"
        )
    }
    let plan = safe(&root, "cross")?;
    let selection = get(&plan, "artifacts/selection.json")?;
    ensure!(
        selection["candidate"] == "decide" && cross::current(&plan, &src)?,
        "stale selection"
    );
    Ok(json!({
        "schema_version":1,"operation":"lease","interface":1,"candidate":"decide",
        "snapshot":selection["analysis"],"selection":hash(read(&plan,"artifacts/selection.json")?),
        "scope":hash(read(&plan,"artifacts/analysis-scope.json")?),
        "plan":hash(read(&plan,"artifacts/plan.md")?),
        "caller":host()?,"source":hash(asset("examples/rust-lease/lib.rs")?),
        "adapter":hash(asset("solutions/bridge/lease/main.blood")?),
        "platform":[std::env::consts::OS,std::env::consts::ARCH,std::env::consts::FAMILY],
        "python":hash(asset("solutions/bridge/host.py")?),"lease_contract":hash(asset("solutions/rust-lease/contracts.json")?),"compiler":pin()?.compiler,"transport":"oneshot-stdio-v1","comparator":"exact",
        "contract":hash(asset("solutions/bridge/cases.json")?),
        "wire":{"request":encode(0,[0;4]),"response":response(0,"on-time"),"decision":["stale","late","on-time"],
        "numbers":"unsigned canonical integers 0..999999","framing":"compact UTF-8 JSON, exact field order, EOF, no extra, optional or null fields","max_bytes":256,"stderr_bytes":4096,"timeout_ms":500,"invalid":"exit 2, invalid LF"},
        "review":{"type":"manual fixture review","shadow":true,"fallback":true,
        "basis":"decide only compares supplied values. Rust supplies time, reaps children and commits once after route selection.",
        "unresolved":"see selection facts. No eligibility inherited by callers or other artifacts",
        "rejected":"delivery write: retain in caller to prevent duplicate effects",
        "properties":"stale first, inclusive deadline, ordered idempotent effects","controls":["exclusive deadline","shared error","swapped timestamps"]},
        "selection_policy":"operator pins verification.json SHA-256 plus executable path per invocation. Recheck plan, captures, host and executable. Roll back with bridge rollback"
    }))
}
pub(super) fn plan(w: &Path) -> Result<Value> {
    donor::fresh(w)?;
    let src = w.join("source");
    copy("examples/rust-lease/", &src)?;
    cross::selected(&src, &w.join("cross"), "decide")?;
    let v = boundary(w)?;
    put(w, "boundary.json", v.clone())?;
    Ok(v)
}
fn checked(w: &Path) -> Result<Value> {
    let b = boundary(w)?;
    ensure!(get(w, "boundary.json")? == b, "stale boundary");
    Ok(b)
}
fn invalid() -> Vec<Vec<u8>> {
    let q = encode(0, [0; 4]);
    let mut v = vec![
        vec![0xff],
        vec![b' '; 257],
        vec![],
        format!("{q}\n").into_bytes(),
        q.replace("lease", "other").into_bytes(),
        q.replace("\"v\":1", "\"v\":2").into_bytes(),
    ];
    for field in [
        "true",
        "-1",
        "1.0",
        "1000000",
        "9007199254740993",
        "null",
        "\"０\"",
        "0,\"active\":0",
        "0,\"extra\":0",
    ] {
        v.push(
            q.replace("\"active\":0", &format!("\"active\":{field}"))
                .into_bytes(),
        )
    }
    v
}
fn inputs() -> Result<Vec<Vec<u8>>> {
    Ok(cases()?
        .into_iter()
        .enumerate()
        .map(|(id, c)| encode(id, c.2).into_bytes())
        .chain(invalid())
        .collect())
}
fn replay(w: &Path) -> Result<Value> {
    let queue = cases()?;
    let mut rows = vec![];
    let mut effects = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (id, input) in inputs()?.iter().enumerate() {
        let (target, out, err) = observe(w, &format!("captures/target/{id}"), input)?;
        let code = &target["exit"]["code"];
        if let Some((name, _, _, want, _)) = queue.get(id) {
            let (source, rust, diagnostics) = observe(w, &format!("captures/source/{id}"), input)?;
            let expected = response(id, want);
            let a = rust == expected.as_bytes()
                && diagnostics.is_empty()
                && source["exit"]["code"] == 0;
            let valid = out == expected.as_bytes() && err.is_empty() && code == 0;
            let (_, order, x, _, commit) = &queue[id];
            let changed = valid && want == "on-time" && seen.insert(order);
            if changed {
                effects.push(json!([id, order, x[0], x[3]]));
            }
            let b = valid && changed == *commit;
            let delta = diff("stdout", &rust, &out);
            rows.push(json!({"property":name,"source":source,"target":target,"difference":delta,"verdict":verdict(delta.is_none() && diagnostics==err && code==&source["exit"]["code"],a,b)}));
        } else {
            let valid = code == 2 && out.is_empty() && err == b"invalid\n";
            rows.push(json!({"property":"invalid","target":target,"verdict":if valid{"supported"}else{"candidate_regression"}}));
        }
    }
    Ok(
        json!({"projected_effects":effects,"supported":rows.iter().all(|r|r["verdict"]=="supported"),"cases":rows}),
    )
}
pub(super) fn verify(root: &Path, path: &Path, w: &Path, build: Value) -> Result<Value> {
    let output = clean(w)?;
    ensure!(
        output.parent().context("missing parent")?.join("plan") == clean(root)?,
        "blocked: verification and plan must be siblings under a common root with plan named plan"
    );
    let boundary = checked(root)?;
    ensure!(path.is_file(), "blocked: missing executable");
    let binding = Binding {
        path: path.into(),
        sha: digest(path)?,
    };
    donor::fresh(w)?;
    let queue = cases()?;
    for (id, input) in inputs()?.iter().enumerate() {
        if let Some(c) = queue.get(id) {
            save(
                w,
                &format!("captures/source/{id}"),
                input,
                Output {
                    state: "exit".into(),
                    code: Some(0),
                    out: response(id, original(c.2)).into_bytes(),
                    err: vec![],
                },
            )?;
        }
        save(
            w,
            &format!("captures/target/{id}"),
            input,
            binding.call(input)?,
        )?;
    }
    binding.check()?;
    let results = replay(w)?;
    let data = json!({"schema_version":1,"artifact":binding.sha,"build":build,"boundary":boundary,"results":results});
    put(w, "verification.json", data)?;
    Ok(
        json!({"supported":results["supported"],"receipt":hash(read(w,"verification.json")?),"artifact":binding.sha}),
    )
}
pub(super) fn report_saved(w: &Path) -> Result<Value> {
    let w = clean(w)?;
    let v = get(&w, "verification.json")?;
    let results = replay(&w)?;
    let current = checked(&w.parent().context("missing parent")?.join("plan"))
        .is_ok_and(|b| v["boundary"] == b);
    ensure!(v["results"] == results, "inconsistent verification");
    Ok(
        json!({"origin":"offline replay","current":current,"artifact":v["artifact"],"boundary":v["boundary"],"results":results}),
    )
}
pub(super) fn authorize(w: &Path, receipt: &str) -> Result<String> {
    let w = clean(w)?;
    let bytes = read(&w, "verification.json")?;
    ensure!(hash(&bytes) == receipt, "blocked: verification receipt");
    let v: Value = serde_json::from_slice(&bytes)?;
    let plan = w.parent().context("missing parent")?.join("plan");
    ensure!(
        v["schema_version"] == 1
            && v["boundary"] == checked(&plan)?
            && v["results"]["supported"] == true
            && v["results"] == replay(&w)?,
        "blocked: stale or failed verification"
    );
    Ok(string(&v, "artifact")?.into())
}

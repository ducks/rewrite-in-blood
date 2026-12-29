use super::*;
use crate::evidence::{diff, observe};
use crate::examples::{build, copy, save};
use crate::process::{execute, tool};

pub(crate) fn verdict(parity: bool, a: bool, b: bool) -> &'static str {
    match (parity, a, b) {
        (true, true, true) => "supported",
        (true, false, false) => "contract_conflict",
        (false, true, false) => "candidate_regression",
        (false, false, true) => "possible_correction",
        (false, false, false) => "both_violate",
        _ => "unresolved",
    }
}
#[derive(Default, PartialEq, Debug)]
struct Observation {
    code: i32,
    out: Vec<u8>,
    err: Vec<u8>,
    file: Option<Vec<u8>>,
}
impl Observation {
    fn expected(c: &Case, file: bool) -> Self {
        let mut obs = Self::default();
        match &c.expected {
            None => {
                obs.code = 2;
                obs.err = b"invalid\n".to_vec()
            }
            Some(s) if file => obs.file = Some(s.as_bytes().to_owned()),
            Some(s) => obs.out = s.as_bytes().to_owned(),
        }
        obs
    }
    fn difference(&self, b: &Self) -> Option<Value> {
        if self.code != b.code {
            return Some(json!({"field":"status","source":self.code,"target":b.code}));
        }
        diff("stdout",&self.out,&b.out).or_else(||diff("stderr",&self.err,&b.err)).or_else(||match (&self.file,&b.file){
 (Some(a),Some(b))=>diff("records.txt",a,b),
 (None,None)=>None,
 _=>Some(json!({"field":"records.txt","presence":[self.file.is_some(),b.file.is_some()]}))
 })
    }
}
fn observation(w: &Path, side: &str, s: &Spec, c: &Case) -> Result<(Value, Observation)> {
    let dir = format!("{side}/{}", c.id);
    let (mut meta, out, err) = observe(w, &dir, c.input.as_bytes())?;
    let mut file = None;
    for f in &s.files {
        let name = format!("{dir}/files/{f}");
        if safe(w, &name)?.try_exists()? {
            file = Some(read(w, &name)?);
        }
        meta["files"][f] = json!(file.as_ref().map(hash));
    }
    let code = meta["exit"]["code"].as_i64().context("missing code")? as i32;
    Ok((
        meta,
        Observation {
            code,
            out,
            err,
            file,
        },
    ))
}
fn ledger(w: &Path, s: &Spec, mut r: Value) -> Result<Value> {
    let mut rows = BTreeMap::new();
    let mut props = BTreeMap::new();
    for c in &s.cases {
        let (a, x) = observation(w, "source", s, c)?;
        let (b, y) = observation(w, "target", s, c)?;
        let expected = Observation::expected(c, !s.files.is_empty());
        let kind = verdict(x == y, x == expected, y == expected);
        let status = props.entry(&c.property).or_insert("matches_tested_cases");
        if kind != "supported" && *status != "review" {
            *status = if x == expected {
                "incompatible"
            } else {
                "review"
            };
        }
        rows.insert(
            &c.id,
            json!({
                "property": c.property,
                "stdin": c.sha256,
                "source": a,
                "target": b,
                "parity": x==y,
                "source_ok": x==expected,
                "target_ok": y==expected,
                "assessment": kind,
                "difference": x.difference(&y),
                "source_contract": expected.difference(&x),
                "target_contract": expected.difference(&y),
            }),
        );
    }
    if r["checks"] == "failed" {
        for status in props.values_mut() {
            if *status == "matches_tested_cases" {
                *status = "review";
            }
        }
    }
    r["properties"] = json!(props);
    r["cases"] = json!(rows);
    Ok(r)
}
pub(super) fn load(w: &Path) -> Result<Value> {
    ensure!(!w.is_symlink(), "unsafe run");
    let r: Value = serde_json::from_slice(&read(w, "run.json")?)?;
    let s = spec(string(&r["identity"], "id")?)?;
    let negative = r["identity"]["negative"]
        .as_bool()
        .context("missing mode")?;
    ensure!(
        r["schema_version"] == 2 && r["identity"] == s.identity(negative)?,
        "stale or confounded identity, new baseline required"
    );
    let digest = string(&r["compiler"], "sha256")?;
    ensure!(
        digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
        "invalid compiler digest"
    );
    string(&r["compiler"], "version")?;
    string(&r, "runtime")?;
    ensure!(
        matches!(r["checks"].as_str(),Some("build only") if negative)
            || (!negative
                && matches!(
                    r["checks"].as_str(),
                    Some("failed" | "build, check, lint, test passed")
                )),
        "missing check state"
    );
    for (name, expected) in r["artifacts"]
        .as_object()
        .context("missing artifact index")?
    {
        ensure!(
            matches!(
                name.as_str(),
                "reduction.json" | "original.txt" | "reduced.txt" | "build.json"
            ) && hash(read(w, name)?) == *expected,
            "stale reduction artifact"
        );
    }
    ensure!(ledger(w, &s, r.clone())? == r, "stale observations");
    ensure!(
        read(w, "run.sha256")? == hash(r.to_string()).as_bytes(),
        "changed manifest"
    );
    Ok(r)
}
pub(crate) fn digest(path: &Path) -> Result<String> {
    let mut h = Sha256::new();
    std::io::copy(&mut fs::File::open(path)?, &mut h)?;
    Ok(format!("{:x}", h.finalize()))
}
pub(super) fn resolve(name: &str) -> Result<PathBuf> {
    if name == "blood" {
        return tool(name);
    }
    let path = Path::new(name);
    ensure!(
        path.is_absolute() && path.is_file(),
        "blocked: supply an absolute path to a local Blood compiler"
    );
    Ok(path.to_owned())
}
pub(crate) fn compiler(dir: &Path, path: &Path) -> Result<Value> {
    let version = |d: &Path| execute(d, path, &["-V"], &[], 10)?.success();
    let outside = version(tempfile::tempdir()?.path())?;
    let inside = version(dir)?;
    ensure!(
        inside.starts_with("blood ") && outside == inside,
        "blocked: unexpected compiler or project version selection"
    );
    let mut binary = path.canonicalize()?;
    let mut wrappers = vec![];
    let mut std_store = None;
    // Follow only literal, immutable Nix wrapper references. Never evaluate shell text.
    for _ in 0..3 {
        if !binary.starts_with("/nix/store") || binary.metadata()?.len() > 16384 {
            break;
        }
        let Ok(script) = fs::read_to_string(&binary) else {
            break;
        };
        for line in script.lines() {
            if let Some(p) = line
                .strip_prefix("export BLOOD_STD_STORE='")
                .and_then(|x| x.strip_suffix('\''))
            {
                std_store = Some(p.to_owned());
            }
        }
        let Some(next) = script.lines().find_map(|l| {
            l.strip_prefix("exec \"")
                .and_then(|x| x.split_once('"'))
                .map(|x| PathBuf::from(x.0))
        }) else {
            break;
        };
        if !next.starts_with("/nix/store") || !next.ends_with("blood") {
            break;
        }
        wrappers.push(json!({"path":binary,"sha256":digest(&binary)?}));
        binary = next.canonicalize()?;
    }
    Ok(json!({
        "requested": path,
        "version": inside,
        "outside": outside,
        "binary": binary,
        "sha256": digest(&binary)?,
        "wrappers": wrappers,
        "stdlib": std_store,
    }))
}
fn capture(w: &Path, s: &Spec, side: &str, exe: &Path) -> Result<()> {
    for c in &s.cases {
        let tmp = tempfile::tempdir()?;
        let input = c.input.as_bytes();
        let result = execute(tmp.path(), exe, &[], input, 5)?;
        let base = format!("{side}/{}", c.id);
        let state = result.state.clone();
        save(w, &base, input, result)?;
        ensure!(state == "exit", "blocked: {base} {state}");
        for f in &s.files {
            if safe(tmp.path(), f)?.try_exists()? {
                write(w, &format!("{base}/files/{f}"), read(tmp.path(), f)?)?
            }
        }
    }
    Ok(())
}
fn source(d: &Path, w: &Path, s: &Spec, baseline: Option<(&Path, &Value)>) -> Result<String> {
    if let Some((dir, r)) = baseline {
        for c in &s.cases {
            let (meta, obs) = observation(dir, "source", s, c)?;
            ensure!(meta == r["cases"][&c.id]["source"], "changed source");
            let base = format!("source/{}", c.id);
            for f in ["stdin", "stdout", "stderr", "exit.json"] {
                let path = format!("{base}/{f}");
                write(w, &path, read(dir, &path)?)?
            }
            if let Some(file) = obs.file {
                write(w, &format!("{base}/files/records.txt"), file)?
            }
            ensure!(
                observation(w, "source", s, c)?.0 == meta,
                "changed source during copy"
            );
        }
        return Ok(string(r, "runtime")?.into());
    }

    let version = compile_source(d, s)?;
    capture(w, s, "source", &d.join("original"))?;
    Ok(version)
}
fn compile_source(d: &Path, s: &Spec) -> Result<String> {
    copy(&format!("corpus/{}/source/", s.id), d)?;
    let rt = tool("rustc")?;
    let version = process::probe("rustc")?;
    build(
        d,
        &rt,
        &["--edition=2021", "--test", "main.rs", "-o", "tests"],
    )?;
    build(d, &d.join("tests"), &[])?;
    build(d, &rt, &["--edition=2021", "main.rs", "-o", "original"])?;
    Ok(version)
}
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub(super) fn live(
    s: &Spec,
    w: &Path,
    negative: bool,
    name: &str,
    baseline: Option<(&Path, &Value)>,
) -> Result<Value> {
    let start = now();
    let src = tempfile::tempdir()?;
    let runtime = source(src.path(), w, s, baseline)?;
    let temp = tempfile::tempdir()?;
    // Keep both the package and its parent separate from sibling compiler caches.
    let package = temp.path().join("package");
    let d = package.as_path();
    write(d, "main.blood", s.target(negative)?)?;
    write(d, "package.blood", s.file("blood/package.blood")?)?;
    let blood = resolve(name)?;
    let info = compiler(d, &blood)?;
    let mut checks_failed = false;
    for args in [
        &["build", "-o", "app"][..],
        &["check"],
        &["lint"],
        &["test"],
    ] {
        if negative && args[0] != "build" {
            continue;
        }
        let result = execute(d, &blood, args, &[], 120)?;
        if args[0] == "test" && result.success().is_ok() {
            ensure!(
                String::from_utf8_lossy(&result.out).contains("passed=1"),
                "blocked: missing Blood test result"
            );
        }
        if result.success().is_err() {
            let message = String::from_utf8_lossy(&result.err);
            put(
                w,
                "build.json",
                json!({
                    "compiler": info,
                    "phase": args,
                    "state": result.state,
                    "code": result.code,
                    "rejection": matches!(args[0],"build"|"check")&&message.contains("rejected"),
                    "stderr": message,
                    "stdout": String::from_utf8_lossy(&result.out),
                }),
            )?;
            // A test failure after a successful build may itself be a regression.
            // Retain native observations without endorsing the candidate.
            if args[0] != "build" && result.state == "exit" {
                checks_failed = true;
                break;
            }
            result.success()?;
        }
    }
    capture(w, s, "target", &d.join("app"))?;
    let mut reproduce = json!([
        "rewrite-in-blood",
        "corpus",
        "run",
        s.id,
        "--toolchain",
        blood,
        "--output",
        "NEW"
    ]);
    if negative {
        reproduce.as_array_mut().unwrap().push(json!("--negative"));
    }
    let mut r = ledger(
        w,
        s,
        json!({
          "schema_version":2,"cli":VERSION,"start":start,"finish":now(),
          "identity":s.identity(negative)?,"compiler":info,"runtime":runtime,
          "source_mode":if baseline.is_some(){"validated frozen captures"}else{"native tests and execution"},
          "baseline":baseline.map(|(_,r)|hash(r.to_string())),
          "checks":if checks_failed{"failed"}else if negative{"build only"}else{"build, check, lint, test passed"},
          "environment":"process-v1 cleared; HOME temporary, BLOOD_CACHE_DIR fresh per invocation, BLOOD_TOOLCHAIN local, AUTO=0, OFFLINE=1, CALLS off, LC_ALL=C, PATH linker and system, RUSTUP_AUTO_INSTALL=0",
          "reproduce":reproduce
        }),
    )?;
    if s.id == "top" {
        for id in ["history", "tie", "mixed"] {
            if r["cases"][id]["assessment"] == "candidate_regression" {
                let input = read(w, &format!("source/{id}/stdin"))?;
                if baseline.is_some()
                    && compile_source(src.path(), s).ok().as_ref() != Some(&runtime)
                {
                    put(
                        w,
                        "reduction.json",
                        json!({"stop":"skipped, matching original runtime unavailable"}),
                    )?;
                    break;
                }
                if let Err(e) = reduce::top(
                    w,
                    &src.path().join("original"),
                    &d.join("app"),
                    std::str::from_utf8(&input)?,
                    &r["reproduce"],
                ) {
                    put(
                        w,
                        "reduction.json",
                        json!({"stop":"unstable or unsupported failure class","cause":e.to_string()}),
                    )?;
                }
                break;
            }
        }
    }
    let mut artifacts = BTreeMap::new();
    for name in [
        "reduction.json",
        "original.txt",
        "reduced.txt",
        "build.json",
    ] {
        if safe(w, name)?.try_exists()? {
            artifacts.insert(name, hash(read(w, name)?));
        }
    }
    r["artifacts"] = json!(artifacts);
    put(w, "run.json", r.clone())?;
    write(w, "run.sha256", hash(r.to_string()))?;
    load(w)
}

pub(super) fn simulate(c: &Case, file: bool, wrong: bool) -> bool {
    let expected = Observation::expected(c, file);
    let mut candidate = Observation::expected(c, file);
    if wrong {
        candidate
            .file
            .as_mut()
            .unwrap_or(&mut candidate.out)
            .push(b'!');
    }
    verdict(candidate == expected, true, candidate == expected) == "supported"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn simulated(dir: &Path, wrong: bool) -> Result<Value> {
        let s = spec("top")?;
        for c in &s.cases {
            for side in ["source", "target"] {
                let mut x = Observation::expected(c, false);
                if wrong && side == "target" && c.id == "tie" {
                    x.out = c.input.as_bytes().to_owned();
                }
                save(
                    dir,
                    &format!("{side}/{}", c.id),
                    c.input.as_bytes(),
                    process::Output {
                        state: "exit".into(),
                        code: Some(x.code),
                        out: x.out,
                        err: x.err,
                    },
                )?;
            }
        }
        let r = ledger(
            dir,
            &s,
            json!({
                "schema_version": 2,
                "identity": s.identity(false)?,
                "compiler": {"version":"synthetic",
                "sha256": hash("fixture"),
                "requested": "./DO-NOT-EXECUTE"},
                "runtime": "synthetic",
                "artifacts": {},
                "checks":"build, check, lint, test passed","secret": "HIDDEN-SENTINEL",
            }),
        )?;
        put(dir, "run.json", r.clone())?;
        write(dir, "run.sha256", hash(r.to_string()))?;
        Ok(r)
    }
    #[test]
    fn donor_invalid() {
        let mut s = spec("top").unwrap();
        s.properties.remove("ORDER");
        assert!(s.validate().is_err());
        s.cases.clear();
        assert!(s.validate().is_err());
        let mut s = spec("dns").unwrap();
        s.files[0] = "../file".into();
        assert!(s.validate().is_err());
        assert!(registry(Lookup::Show { id: "ORDER".into() }, vec![]).is_err());
    }
    #[test]
    fn donor_independent() {
        assert_eq!(verdict(true, false, false), "contract_conflict");
        assert_eq!(verdict(false, false, true), "possible_correction");
        assert_eq!(verdict(false, false, false), "both_violate");
        let a = Observation::default();
        let mut b = Observation {
            code: 1,
            ..Default::default()
        };
        assert_eq!(a.difference(&b).unwrap()["field"], "status");
        b.code = 0;
        b.file = Some(vec![]);
        assert_eq!(a.difference(&b).unwrap()["presence"], json!([false, true]));
    }
    #[test]
    fn donor_integrity() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let d = temp.path();
        let good = simulated(d, false)?;
        assert_eq!(load(d)?, good);
        for key in ["revision", "policy", "target", "cases"] {
            let mut bad = good.clone();
            bad["identity"][key] = json!("changed");
            put(d, "run.json", bad.clone())?;
            write(d, "run.sha256", hash(bad.to_string()))?;
            assert!(load(d).is_err());
        }
        simulated(d, false)?;
        write(d, "source/tie/stdout", "corrupt")?;
        assert!(load(d).is_err());
        for state in ["signaled", "timeout", "truncated", "failed-to-launch"] {
            for side in ["target", "source"] {
                put(
                    d,
                    &format!("{side}/tie/exit.json"),
                    json!({"schema_version":1,"termination":state,"code":null}),
                )?;
            }
            assert!(
                load(d)
                    .unwrap_err()
                    .to_string()
                    .contains("incomplete capture")
            );
        }
        simulated(d, false)?;
        fs::remove_file(d.join("source/tie/stdout"))?;
        assert!(load(d).is_err());
        Ok(())
    }
    #[test]
    fn donor_conflict() -> Result<()> {
        let good = tempfile::tempdir()?;
        let bad = tempfile::tempdir()?;
        let r = simulated(good.path(), false)?;
        simulated(bad.path(), true)?;
        let runs = vec![good.path().to_owned(), bad.path().to_owned()];
        let show = || Lookup::Show {
            id: "top.ORDER".into(),
        };
        let row = registry(show(), runs.clone())?;
        assert_eq!(row["conflict"], true);
        assert_eq!(row, registry(show(), runs.into_iter().rev().collect())?);
        let mut out = public(&r);
        study::validate(&out)?;
        assert!(!out.to_string().contains("SENTINEL"));
        out["secret"] = json!("leak");
        assert!(study::validate(&out).is_err());
        Ok(())
    }
}

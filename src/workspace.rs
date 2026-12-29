use super::*;
use std::io::Read;
pub const TEMPLATES: [(&str, &str); 5] = [
    ("AGENTS.md", "templates/entry.md"),
    ("CLAUDE.md", "templates/entry.md"),
    (".arf/roadmap.arf", "templates/roadmap.arf"),
    (".arf/specs/migration.arf", "templates/migration.arf"),
    ("artifacts/plan.md", "templates/plan.md"),
];
pub fn safe(root: &Path, name: &str) -> Result<PathBuf> {
    let mut p = root.to_owned();
    for part in name.split('/') {
        ensure!(
            !matches!(part, "" | "." | "..") && !part.contains('\\'),
            "invalid relative path {name}"
        );
        p.push(part);
        match p.symlink_metadata() {
            Ok(m) => ensure!(!m.is_symlink(), "symlink {name}"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(p)
}
pub fn read(root: &Path, name: &str) -> Result<Vec<u8>> {
    let p = safe(root, name)?;
    ensure!(p.is_file(), "missing regular file {name}");
    let mut v = vec![];
    fs::File::open(p)?.take(1048577).read_to_end(&mut v)?;
    ensure!(v.len() <= 1048576, "file over limit {name}");
    Ok(v)
}
pub fn write(root: &Path, name: &str, b: impl AsRef<[u8]>) -> Result<()> {
    let p = safe(root, name)?;
    let dir = p.parent().unwrap();
    fs::create_dir_all(dir)?;
    let mut f = tempfile::NamedTempFile::new_in(dir)?;
    f.write_all(b.as_ref())?;
    f.persist(p)?;
    Ok(())
}
pub fn put(root: &Path, name: &str, v: Value) -> Result<()> {
    write(root, name, serde_json::to_vec_pretty(&v)?)
}
pub fn get(root: &Path, name: &str) -> Result<Value> {
    let v: Value =
        serde_json::from_slice(&read(root, name)?).with_context(|| format!("invalid {name}"))?;
    ensure!(v["schema_version"] == 1, "schema {name}");
    Ok(v)
}
pub fn string<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str()
        .filter(|s| !s.trim().is_empty())
        .with_context(|| format!("missing {k}"))
}
pub fn init(src: &Path, out: &Path, lang: &str, intent: &str) -> Result<Value> {
    guide(lang)?;
    ensure!(
        matches!(intent, "assessment-only" | "plan-only" | "port-one-slice"),
        "invalid intent"
    );
    let src = src.canonicalize()?;
    ensure!(src.is_dir(), "source must be directory");
    let name = out.file_name().context("invalid output")?;
    let parent = out.parent().context("missing parent")?;
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    let mut relative = false;
    for c in parent.components() {
        match c {
            std::path::Component::ParentDir => ensure!(!relative, "output traversal"),
            std::path::Component::Normal(_) => relative = true,
            _ => (),
        }
    }
    let parent = parent.canonicalize()?;
    let dest = parent.join(name);
    ensure!(
        !dest.starts_with(&src) && dest.symlink_metadata().is_err(),
        "output exists or inside source"
    );
    let w = tempfile::Builder::new()
        .prefix(".rib-")
        .tempdir_in(parent)?;
    let root = w.path();
    for (p, b) in ASSETS {
        if p.starts_with("skills")
            || p.starts_with("guides/")
            || p.starts_with("upstream/")
            || p.starts_with("schemas/")
        {
            write(root, p, b)?
        }
    }
    for (p, t) in TEMPLATES {
        write(root, p, asset(t)?)?
    }
    for p in ["assessment", "report", "decisions"] {
        write(root, &format!("artifacts/{p}.md"), "# Draft\n")?
    }
    for p in ["contracts", "compatibility", "inventory", "evidence"] {
        put(
            root,
            &format!("artifacts/{p}.json"),
            json!({"schema_version":1,"draft":true}),
        )?
    }
    for p in ["blood", "fixtures"] {
        fs::create_dir(root.join(p))?
    }
    put(
        root,
        "migration.json",
        json!({"schema_version":1,"version":VERSION,"catalog":revision(),"source":src,"from":lang,"intent":intent,"upstream":pin()?.revision,"revision":"unknown"}),
    )?;
    publish(root, &dest)?;
    let _ = w.keep();
    Ok(json!({"created":dest,"intent":intent,"draft":true}))
}
#[cfg(target_os = "linux")]
pub(crate) fn publish(root: &Path, dest: &Path) -> Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let a = std::ffi::CString::new(root.as_os_str().as_bytes())?;
    let b = std::ffi::CString::new(dest.as_os_str().as_bytes())?;
    // Both C strings live across the syscall. Never replace a racing destination.
    if unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            a.as_ptr(),
            libc::AT_FDCWD,
            b.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    } != 0
    {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}
#[cfg(not(target_os = "linux"))]
pub(crate) fn publish(_: &Path, _: &Path) -> Result<()> {
    bail!("blocked: exclusive workspace creation requires Linux")
}
const CROSS_CATALOG: &str = "da09a1e755172786f68a17df452ada27ca1666199c99568bdbf918d1e93061d7";
const DONOR_CATALOG: &str = "f2b6f5c79188ff539574d52b62cc703803d2ba3add7282abacbc504bf6a3f0eb";
const LEGACY: &str = "e34474a1c10d8f62c17291f5bf8f3d3c164d3356e218370103481de7e2adff71";
pub fn metadata(w: &Path) -> Result<Value> {
    let m = get(w, "migration.json")?;
    guide(string(&m, "from")?)?;
    ensure!(
        (m["catalog"] == revision()
            || m["catalog"] == CROSS_CATALOG
            || m["catalog"] == DONOR_CATALOG
            || m["catalog"] == LEGACY)
            && m["upstream"] == pin()?.revision,
        "catalog or pin changed"
    );
    ensure!(
        matches!(
            string(&m, "intent")?,
            "assessment-only" | "plan-only" | "port-one-slice"
        ) && (m["version"] == VERSION
            || (m["catalog"] == LEGACY
                && matches!(
                    m["version"].as_str(),
                    Some("0.1.0" | "20261227.0.0" | "20261227.1.0")
                )))
            && m["revision"].is_string(),
        "invalid migration metadata"
    );
    let src = Path::new(string(&m, "source")?);
    ensure!(
        src.canonicalize()? == src && !w.canonicalize()?.starts_with(src),
        "source alias or workspace inside source"
    );
    Ok(m)
}
fn legacy_asset(path: &str, data: &[u8], catalog: &Value) -> Result<bool> {
    let hashes: Value = serde_json::from_slice(asset(
        if catalog == CROSS_CATALOG || path == "skills.json" {
            "corpus/v3-skills.json"
        } else if catalog == DONOR_CATALOG {
            "corpus/v2-skills.json"
        } else {
            "corpus/v1-skills.json"
        },
    )?)?;
    Ok(hashes[path] == hash(data))
}
pub fn check(w: &Path) -> Result<()> {
    let catalog = metadata(w)?["catalog"].clone();
    let legacy = catalog == CROSS_CATALOG || catalog == LEGACY || catalog == DONOR_CATALOG;
    for (p, b) in ASSETS {
        if p.starts_with("skills")
            || p.starts_with("guides/")
            || p.starts_with("upstream/")
            || p.starts_with("schemas/")
        {
            if legacy
                && matches!(
                    *p,
                    "skills/rib-bridge/SKILL.md" | "skills/rib-shadow/SKILL.md"
                )
            {
                continue;
            }
            let data = read(w, p)?;
            ensure!(
                data == *b || (legacy && legacy_asset(p, &data, &catalog)?),
                "changed asset {p}"
            )
        }
    }
    for p in ["contracts", "compatibility", "inventory", "evidence"] {
        get(w, &format!("artifacts/{p}.json"))?;
    }
    if get(w, CONTRACT)?["draft"] != true {
        crate::evidence::contract(w)?;
    }
    if get(w, EVIDENCE)?["draft"] != true {
        crate::evidence::recheck(w)?;
    }
    let state = status(w)?;
    ensure!(
        !string(&state, "next")?.starts_with("stale"),
        "{}",
        state["next"]
    );
    Ok(())
}
pub const INV: &str = "artifacts/inventory.json";
pub const COMP: &str = "artifacts/compatibility.json";
pub const CONTRACT: &str = "artifacts/contracts.json";
pub const EVIDENCE: &str = "artifacts/evidence.json";
pub fn snapshot(src: &Path, files: &[String]) -> Result<Value> {
    ensure!(
        !files.is_empty() && files.len() <= 128,
        "declare 1..128 files via --file or --review"
    );
    let mut map = serde_json::Map::new();
    for f in files {
        let b = read(src, f)?;
        map.insert(f.clone(), json!({"bytes":b.len(),"sha256":hash(b)}));
    }
    Ok(json!(map))
}
#[derive(Deserialize)]
struct Review {
    goal: String,
    files: Vec<String>,
    benefit: String,
    features: Vec<[String; 9]>,
}
pub fn assess(w: &Path, files: Vec<String>, review: Option<&Path>) -> Result<Value> {
    assess_with(w, files, review, None)
}
pub fn assess_with(
    w: &Path,
    mut files: Vec<String>,
    review: Option<&Path>,
    lead: Option<Value>,
) -> Result<Value> {
    let m = metadata(w)?;
    let src = Path::new(string(&m, "source")?);
    let r = if let Some(p) = review {
        serde_json::from_slice::<Review>(&read(
            p.parent().context("review path")?,
            p.file_name()
                .context("review filename")?
                .to_str()
                .context("review path")?,
        )?)?
    } else {
        if files.is_empty() {
            for f in [
                "main.py",
                "Cargo.toml",
                "src/main.rs",
                "main.rs",
                "lib.rs",
                "go.mod",
                "main.go",
                "dependencies.txt",
                "parser.py",
            ] {
                if safe(src, f)?.is_file() {
                    files.push(f.into())
                }
            }
        }
        Review {
            files,
            goal: "Confirm the selected caller".into(),
            benefit: "unknown".into(),
            features: vec![],
        }
    };
    ensure!(
        !r.goal.trim().is_empty()
            && !r.benefit.trim().is_empty()
            && r.features.iter().flatten().all(|s| !s.trim().is_empty()),
        "incomplete review"
    );
    let observations = snapshot(src, &r.files)?;
    let mut rows = vec![];
    let mut blockers = vec![];
    let mut retained = false;
    let mut slice = false;
    let mut critical_gap = false;
    let mut stop = false;
    for [
        id,
        responsibility,
        file,
        candidate,
        state,
        evidence,
        uncertainty,
        fallback,
        impact,
    ] in r.features
    {
        ensure!(
            observations.get(&file).is_some()
                && matches!(
                    state.as_str(),
                    "verified" | "documented_only" | "unknown" | "incompatible" | "retained"
                )
                && matches!(impact.as_str(), "critical" | "outside" | "slice"),
            "invalid feature {id}"
        );
        critical_gap |= impact == "critical" && state != "verified";
        stop |= impact == "critical" && state == "incompatible";
        retained |= state == "retained";
        slice |= impact == "slice" && matches!(state.as_str(), "verified" | "documented_only");
        if impact != "outside" && state != "verified" {
            blockers.push(id.clone())
        }
        rows.push(json!({"id":id,"responsibility":responsibility,"source":file,"candidate":candidate,"status":state,"evidence":evidence,"uncertainty":uncertainty,"fallback":fallback,"impact":impact}));
    }
    if let Some(record) = lead {
        let id = string(&record, "capability")?.to_string();
        blockers.push(id.clone());
        critical_gap = true;
        rows.push(json!({"id":id,"status":"unknown","evidence":record,"impact":"critical","uncertainty":"Check actual caller requirements, domain and compiler locally"}));
    }
    let (decision, reason) = if stop {
        ("retain", "required_dependency_unavailable")
    } else if retained && slice && !critical_gap {
        ("extract", "retained_boundary")
    } else if !retained && slice && blockers.is_empty() {
        ("proceed", "supported_slice")
    } else {
        ("investigate", "unverified_boundary")
    };
    let v = json!({"schema_version":1,"snapshot":hash(observations.to_string()),"goal":r.goal,"judgments":rows,"decision":decision,"reason":reason,"blockers":blockers,"benefit":r.benefit,"rollback":"Keep original caller","experiment":"Probe first blocker on a minimal reviewed input or identify one caller","reconsider":"Require a supported binding or independent fixture observations","dynamic_dependencies":"unknown","platform_review":["FFI","WASM","UI","production pre-alpha risk"]});
    put(
        w,
        INV,
        json!({"schema_version":1,"observations":observations,"compatibility":hash(v.to_string())}),
    )?;
    put(w, COMP, v.clone())?;
    write(
        w,
        "artifacts/assessment.md",
        format!("# {decision}\n\nReviewed judgments and unresolved risks\n\n```json\n{v:#}\n```\n"),
    )?;
    Ok(v)
}
pub fn status(w: &Path) -> Result<Value> {
    let m = metadata(w)?;
    let inv = get(w, INV)?;
    let comp = get(w, COMP)?;
    let mut v = json!({"intent":m["intent"],"next":"assess declared files","unknown":["dynamic dependencies","release readiness"],"release_ready":false,"decision":comp["decision"]});
    if w.join("artifacts/analysis-scope.json").exists()
        && !cross::current(w, Path::new(string(&m, "source")?)).unwrap_or(false)
    {
        v["next"] = json!("stale source scope, rescan before planning");
        return Ok(v);
    }
    if inv["draft"] == true {
        return Ok(v);
    }
    let names: Vec<_> = inv["observations"]
        .as_object()
        .context("missing observations")?
        .keys()
        .cloned()
        .collect();
    if snapshot(Path::new(string(&m, "source")?), &names)
        .ok()
        .as_ref()
        != Some(&inv["observations"])
        || inv["compatibility"] != hash(comp.to_string())
    {
        v["next"] = json!("stale source or assessment, reassess");
        return Ok(v);
    }
    v["next"] = json!(
        if m["intent"] == "assessment-only" || comp["decision"] == "retain" {
            "stop at assessment"
        } else if comp["decision"] == "investigate" {
            "investigate caller and record reviewed features"
        } else {
            "characterize baseline and specify artifacts/contracts.json"
        }
    );
    if m["intent"] != "assessment-only"
        && comp["decision"] != "retain"
        && comp["decision"] != "investigate"
    {
        let evidence = get(w, EVIDENCE)?;
        if evidence["draft"] != true {
            if let Err(e) = crate::evidence::check_baseline(w) {
                v["next"] = json!(format!("stale or missing source baseline: {e}"));
                return Ok(v);
            }
            match crate::evidence::recheck(w) {
                Ok(summary) => {
                    v["next"] = json!(if summary["matched"] == summary["total"] {
                        "review exclusions, keep original in service"
                    } else {
                        "repair first counterexample"
                    });
                    v["saved_comparison"] = summary;
                }
                Err(e) => v["next"] = json!(format!("stale or incomplete evidence: {e}")),
            }
        } else if get(w, CONTRACT)?["draft"] != true {
            let c = crate::evidence::contract(w)?;
            let plan = String::from_utf8(read(w, "artifacts/plan.md")?)?;
            v["next"] =
                json!(if !c
                    .cases
                    .iter()
                    .all(|case| read(w, &format!("fixtures/{}", case.id)).is_ok())
                {
                    "supply missing contract fixtures"
                } else if crate::evidence::check_baseline(w).is_err() {
                    "capture source observations and seal artifacts/baseline.json"
                } else if !plan.contains("verify")
                    || !plan.contains("roll back")
                    || plan.starts_with("# Draft")
                {
                    "record acceptance and rollback in artifacts/plan.md"
                } else if m["intent"] == "plan-only" {
                    "stop at plan"
                } else if crate::evidence::target(w).is_err() {
                    "confirm captured source baseline before writing blood/"
                } else {
                    "import paired observations"
                });
        }
    }
    Ok(v)
}
pub fn report(w: &Path) -> Result<Value> {
    let mut v = status(w)?;
    v["assessment"] = get(w, COMP)?;
    v["reproduction"] = json!("rewrite-in-blood verify .");
    if safe(w, "artifacts/history/negative.json")?.is_file() {
        v["prior_control"] = get(w, "artifacts/history/negative.json")?["summary"].clone();
    }
    let mut summary = String::from("No current comparison. ");
    if let Some(result) = v.get("saved_comparison") {
        summary = format!(
            "{} of {} cases matched across {} tested properties. {}. Outside scope {}. ",
            result["matched"],
            result["total"],
            result["tested"].as_array().context("properties")?.len(),
            string(result, "origin")?,
            result["excluded"]
        );
    }
    summary.push_str(string(&v, "next")?);
    write(
        w,
        "artifacts/report.md",
        format!(
            "# Migration review\n\n{summary}\n\nSample evidence only. Keep the original live.\n\n```json\n{v:#}\n```\n"
        ),
    )?;
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interrupted_publish_keeps_racing_destination() -> Result<()> {
        let parent = tempfile::tempdir()?;
        let dest = parent.path().join("workspace");
        let staging = tempfile::tempdir_in(parent.path())?;
        write(staging.path(), "partial", "draft")?;
        fs::create_dir(&dest)?;
        assert!(publish(staging.path(), &dest).is_err());
        drop(staging);
        assert_eq!(fs::read_dir(&dest)?.count(), 0);
        assert_eq!(fs::read_dir(parent.path())?.count(), 1);
        Ok(())
    }
}

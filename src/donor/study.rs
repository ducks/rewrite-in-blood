use super::*;
const CONDITIONS: [&str; 4] = ["control", "upstream", "migration", "combined"];
#[derive(Subcommand)]
pub enum Eval {
    Prepare {
        id: String,
        #[arg(long)]
        condition: String,
        #[arg(long)]
        output: PathBuf,
    },
    DryRun {
        id: String,
    },
    Validate {
        directory: PathBuf,
    },
}
pub(super) fn measurements() -> Value {
    json!({
        "model": null,
        "harness": null,
        "provider": null,
        "time_budget_seconds": null,
        "tool_calls": null,
        "input_tokens": null,
        "output_tokens": null,
        "repair_attempts": null,
        "declared_complete": null,
        "independently_accepted": null,
        "cost": null,
    })
}
fn prepare(s: &Spec, condition: &str, w: &Path) -> Result<Value> {
    ensure!(CONDITIONS.contains(&condition), "unknown condition");
    let official = matches!(condition, "upstream" | "combined");
    if official {
        upstream(None).context("blocked: official condition unavailable")?;
    }
    fresh(w)?;
    let dir = w.join("agent");
    fs::create_dir(&dir)?;
    let public = s
        .cases
        .iter()
        .filter(|c| c.public)
        .map(|c| json!({"stdin":c.input,"expected":c.expected}))
        .collect::<Vec<_>>();
    let task = json!({
        "task": format!("port-{}",s.id),
        "language": "blood",
        "promise": s.properties,
        "domain": s.domain,
        "excluded": s.excluded,
        "public": public,
        "compiler": pin()?.compiler,
        "instructions": "Port the supplied Rust operation and adapter to a standalone executable. Use only supplied files and local compiler. No network. Report untested claims.",
        "limits": {"execution_seconds":5,
        "stream_bytes": 65536},
    });
    let mut files = BTreeMap::new();
    let mut add = |p: &str, data: &[u8]| -> Result<()> {
        write(&dir, p, data)?;
        files.insert(p.to_owned(), hash(read(&dir, p)?));
        Ok(())
    };
    add("task.json", &serde_json::to_vec_pretty(&task)?)?;
    for path in ["source/original.rs", "source/main.rs", "source/LICENSE"] {
        add(path, s.file(path)?.as_bytes())?;
    }
    if matches!(condition, "migration" | "combined") {
        add("migration.md", asset("corpus/migration.md")?)?;
    }
    if official {
        for name in pin()?.files.keys() {
            add(
                &format!("official/{name}"),
                asset(&format!("upstream/anomaly/{name}"))?,
            )?;
        }
    }
    let manifest = json!({
        "schema_version": 2,
        "study": "BW-006",
        "task": task["task"],
        "specimen": s.id,
        "condition": condition,
        "files": files,
        "measurements": measurements(),
        "isolation": "Expose only agent/. Disable global instructions, network, sibling access and unrelated tools externally.",
    });
    put(w, "manifest.json", manifest.clone())?;
    Ok(manifest)
}
fn dry(s: &Spec) -> Result<Value> {
    let tmp = tempfile::tempdir()?;
    let mut arms = vec![];
    for condition in CONDITIONS {
        let mut arm = prepare(s, condition, &tmp.path().join(condition))?;
        arm["simulated"] = json!(true);
        arms.push(arm);
    }
    let witness = s
        .cases
        .iter()
        .find(|c| c.id == s.mutation[3])
        .context("witness")?;
    let mut trials = vec![];
    for wrong in [false, true] {
        let accepted = run::simulate(witness, !s.files.is_empty(), wrong);
        ensure!(accepted != wrong, "failed independent check");
        let mut m = measurements();
        m["declared_complete"] = json!(true);
        m["independently_accepted"] = json!(accepted);
        trials.push(json!({"simulated":true,"wrong":wrong,"measurements":m}));
    }
    Ok(json!({"study":"BW-006","simulated":true,"arms":arms,"trials":trials}))
}
pub(super) fn validate(v: &Value) -> Result<()> {
    let s = spec(string(v, "specimen")?)?;
    let negative = v["negative"].as_bool().context("missing negative")?;
    let props = v["properties"].as_object().context("properties")?;
    ensure!(
        props.keys().eq(s.properties.keys())
            && props.values().all(|v| matches!(
                v.as_str(),
                Some("matches_tested_cases" | "review" | "incompatible")
            )),
        "invalid properties"
    );
    let digest = string(v, "compiler_sha256")?;
    ensure!(
        digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
        "compiler hash"
    );
    let record =
        json!({"identity":s.identity(negative)?,"properties":props,"compiler":{"sha256":digest}});
    ensure!(public(&record) == *v, "invalid BW-006 export");
    Ok(())
}
pub(super) fn apply(action: Eval) -> Result<Value> {
    match action {
        Eval::Prepare {
            id,
            condition,
            output,
        } => prepare(&spec(&id)?, &condition, &output),
        Eval::DryRun { id } => dry(&spec(&id)?),
        Eval::Validate { directory } => {
            validate(&serde_json::from_slice(&read(&directory, "bw006.json")?)?)?;
            Ok(json!({"valid":true,"study":"BW-006"}))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn donor_no_leaks() -> Result<()> {
        let mut s = spec("top")?;
        s.mutation[1] = "MUTANT-SENTINEL".into();
        s.cases[3].expected = Some("ANSWER-SENTINEL".into());
        s.cases[3].input = "PRIVATE-SENTINEL".into();
        let temp = tempfile::tempdir()?;
        let mut task = None;
        for name in CONDITIONS {
            let w = temp.path().join(name);
            let m = prepare(&s, name, &w)?;
            let files = m["files"].as_object().unwrap();
            assert_eq!(
                files.contains_key("migration.md"),
                matches!(name, "migration" | "combined")
            );
            assert_eq!(
                files.contains_key("official/skills/blood/SKILL.md"),
                matches!(name, "upstream" | "combined")
            );
            assert_eq!(
                task.get_or_insert(files["task.json"].clone()),
                &files["task.json"]
            );
            for p in files.keys() {
                assert!(!p.ends_with(".blood") && !p.ends_with("AGENTS.md"));
                let bytes = read(&w.join("agent"), p)?;
                assert!(!String::from_utf8_lossy(&bytes).contains("-SENTINEL"));
            }
        }
        Ok(())
    }
}

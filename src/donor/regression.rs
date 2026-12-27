use super::*;
#[derive(Subcommand)]
pub enum Regression {
    Report {
        baseline: PathBuf,
        candidate: PathBuf,
    },
}

fn transition(before: &Value, after: &Value) -> &'static str {
    match (before["assessment"].as_str(), after["assessment"].as_str()) {
        (None, None) => "unexecuted",
        (None, _) => "added",
        (_, None) => "removed",
        (Some("supported"), Some("supported")) => "preserved",
        (Some("supported"), Some("candidate_regression")) => "behavioral_regression_candidate",
        (Some("candidate_regression"), Some("supported")) => "now_matches",
        (Some("candidate_regression"), Some("candidate_regression"))
            if before["difference"] == after["difference"] =>
        {
            "persistent_failure"
        }
        (Some("candidate_regression"), Some("candidate_regression")) => "changed_failure",
        _ => "review_contract",
    }
}
fn compare(a: &Value, b: &Value, retry: Option<&Value>) -> Value {
    let cases = |r: &Value| {
        r["cases"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.keys().cloned())
            .collect::<BTreeSet<_>>()
    };
    let mut names = cases(a);
    names.extend(cases(b));
    let controls = a["identity"] == b["identity"]
        && a["runtime"] == b["runtime"]
        && names
            .iter()
            .all(|id| a["cases"][id]["source"] == b["cases"][id]["source"]);
    let mut rows = BTreeMap::new();
    for id in names {
        let x = &a["cases"][&id];
        let y = &b["cases"][&id];
        let mut state = transition(x, y);
        if state == "preserved" && (a["checks"] == "failed" || b["checks"] == "failed") {
            state = "inconclusive_checks_failed"
        }
        if !controls && !x.is_null() && !y.is_null() {
            state = "confounded"
        }
        let repeat = retry.map(|r| {
            if r["compiler"] != b["compiler"] || r["identity"] != b["identity"] {
                "confounded"
            } else if r["checks"] == b["checks"] && r["cases"][&id] == *y {
                "reproduced"
            } else {
                "intermittent"
            }
        });
        rows.insert(
            id,
            json!({
                "property": if y.is_null(){&x["property"]}else{&y["property"]},
                "state": state,
                "repeat": repeat,
                "before": x["difference"],
                "after": y["difference"],
                "assessments": [x["assessment"],y["assessment"]],
            }),
        );
    }
    let same = a["compiler"]["version"] == b["compiler"]["version"];
    json!({
        "controlled": controls,
        "comparison": if !controls{"confounded"}else if same{"same-version repeat"}else{"different toolchains"},
        "same_binary": a["compiler"]["sha256"]==b["compiler"]["sha256"],
        "versions": [a["compiler"]["version"],b["compiler"]["version"]],
        "cases": rows,
        "properties": [a["properties"],b["properties"]],
    })
}
pub(super) fn report_pair(a: &Path, b: &Path) -> Result<Value> {
    let first = load(a)?;
    if b.join("failure.json").exists() {
        let failure: Value = serde_json::from_slice(&read(b, "failure.json")?)?;
        ensure!(
            failure["baseline"] == hash(first.to_string()),
            "confounded baseline"
        );
        return Ok(json!({"result":"unexecuted","failure":failure}));
    }
    let second = match load(b) {
        Ok(r) => r,
        Err(error) => {
            // Quarantine stale claims. Only use names to describe scope changes.
            let data: Value = serde_json::from_slice(&read(b, "run.json")?)?;
            ensure!(
                data["schema_version"] == 2
                    && hash(data.to_string()).as_bytes() == read(b, "run.sha256")?,
                "corrupt candidate manifest"
            );
            let mut changes = BTreeMap::new();
            let old = first["cases"].as_object().context("baseline cases")?;
            let new = data["cases"].as_object().context("candidate cases")?;
            for id in old.keys().chain(new.keys()) {
                let label = if !old.contains_key(id) {
                    "added"
                } else if !new.contains_key(id) {
                    "removed"
                } else {
                    "stale or unexecuted"
                };
                changes.insert(id, label);
            }
            return Ok(
                json!({"controlled":false,"comparison":"confounded","cases":changes,"reason":format!("{error:#}")}),
            );
        }
    };
    let path = safe(b, "retry")?;
    let retry = if path.join("run.json").exists() {
        Some(load(&path)?)
    } else {
        None
    };
    let mut report = compare(&first, &second, retry.as_ref());
    if safe(b, "retry-error.json")?.exists() {
        let failed: Value = serde_json::from_slice(&read(b, "retry-error.json")?)?;
        report["retry_error"] = failed["retry_error"].clone();
    }
    Ok(report)
}
pub(super) fn recheck(a: &Path, b: &Path, name: &str) -> Result<Value> {
    let first = load(a)?;
    let spec = spec(string(&first["identity"], "id")?)?;
    let negative = first["identity"]["negative"] == true;
    fresh(b)?;
    let run = |out: &Path| live(&spec, out, negative, name, Some((a, &first)));
    let result = run(b);
    let retry = match &result {
        Ok(r) => {
            r["checks"] == "failed"
                || r["cases"]
                    .as_object()
                    .unwrap()
                    .values()
                    .any(|c| c["assessment"] != "supported")
        }
        Err(_) => b.join("build.json").is_file(),
    };
    let repeated = retry.then(|| {
        let p = b.join("retry");
        fresh(&p)?;
        run(&p)
    });
    match result {
        Ok(r) => {
            let mut data = compare(&first, &r, repeated.as_ref().and_then(|x| x.as_ref().ok()));
            if let Some(Err(e)) = repeated {
                data["retry_error"] = json!(format!("{e:#}"));
                put(b, "retry-error.json", data.clone())?;
            }
            put(b, "regression.json", data.clone())?;
            Ok(data)
        }
        Err(e) => {
            let cause = format!("{e:#}");
            let build = |p: &Path| {
                read(p, "build.json")
                    .ok()
                    .and_then(|v| serde_json::from_slice::<Value>(&v).ok())
            };
            let one = build(b);
            let two = build(&b.join("retry"));
            let state = if one.is_some()
                && one == two
                && one.as_ref().is_some_and(|v| {
                    v["state"] == "exit" && v["code"] == 1 && v["rejection"] == true
                }) {
                "reproducible build compatibility change"
            } else if matches!(repeated, Some(Ok(_))) {
                "intermittent"
            } else {
                "inconclusive"
            };
            if b.is_dir() {
                put(
                    b,
                    "failure.json",
                    json!({
                        "baseline": hash(first.to_string()),
                        "state": state,
                        "cause": cause,
                        "attempts": [one,two],
                        "unexecuted": first["cases"].as_object().unwrap().keys().collect::<Vec<_>>(),
                    }),
                )?;
            }
            bail!("blocked: {state}: {cause}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn turnover() {
        let ok = json!({"assessment":"supported"});
        let bad = json!({"assessment":"candidate_regression"});
        let a = json!({"cases":{"a":ok,"b":bad},"compiler":{"version":"v","requested":"one"}});
        let b = json!({"cases":{"b":ok,"a":bad},"compiler":{"version":"v","requested":"two"}});
        let r = compare(&a, &b, Some(&a));
        assert_eq!(r["comparison"], "same-version repeat");
        assert_eq!(r["cases"]["a"]["state"], "behavioral_regression_candidate");
        assert_eq!(r["cases"]["a"]["repeat"], "confounded");
        assert_eq!(r["cases"]["b"]["state"], "now_matches");
        let mut intermittent = b.clone();
        intermittent["checks"] = json!("failed");
        let report = compare(&a, &intermittent, Some(&b));
        assert_eq!(report["cases"]["a"]["repeat"], "intermittent");
        assert_eq!(transition(&bad, &bad), "persistent_failure");
        assert_eq!(transition(&Value::Null, &bad), "added");
        assert_eq!(transition(&bad, &Value::Null), "removed");
    }
}

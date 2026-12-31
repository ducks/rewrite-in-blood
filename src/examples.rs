use super::*;
use crate::{evidence::*, process::*};
pub const NAMES: [&str; 4] = ["rust-dispatch", "python-order", "rust-lease", "go-dispatch"];
pub fn copy(prefix: &str, d: &Path) -> Result<()> {
    for (p, b) in ASSETS {
        if let Some(name) = p.strip_prefix(prefix) {
            write(d, name, b)?
        }
    }
    Ok(())
}
pub fn build(dir: &Path, exe: &Path, args: &[&str]) -> Result<String> {
    execute(dir, exe, args, &[], 120)?
        .success()
        .with_context(|| format!("blocked building {args:?}"))
}
fn capture(w: &Path, side: &str, dir: &Path, exe: &Path, args: &[&str], case: &Case) -> Result<()> {
    let data = read(w, &format!("fixtures/{}", case.id))?;
    let result = execute(dir, exe, args, &data, 5)?;
    let base = format!("captures/repaired/{side}/{}", case.id);
    save(w, &base, &data, result)
}
pub fn save(w: &Path, base: &str, data: &[u8], result: Output) -> Result<()> {
    write(w, &format!("{base}/stdin"), data)?;
    write(w, &format!("{base}/stdout"), result.out)?;
    write(w, &format!("{base}/stderr"), result.err)?;
    put(
        w,
        &format!("{base}/exit.json"),
        json!({"schema_version":1,"termination":result.state,"code":result.code}),
    )
}
pub fn run(name: &str, w: &Path) -> Result<Value> {
    let (language, runtime, wrong, right, property) = match name {
        "rust-dispatch" => ("rust", "rustc", "if a < b", "if a <= b", "FIFO"),
        "python-order" => (
            "python",
            "python3",
            "a.name.cmp(b.name)",
            "a.first.cmp(b.first)",
            "FIRST",
        ),
        "rust-lease" => (
            "rust",
            "rustc",
            "arrival < deadline",
            "arrival <= deadline",
            "DEADLINE",
        ),
        "go-dispatch" => ("go", "go", "a.id.cmp(b.id)", "a.seq.cmp(b.seq)", "SEQUENCE"),
        _ => bail!("unknown example {name}"),
    };
    let rt = tool(runtime)?;
    let version = probe(runtime)?;
    let prefix = format!("examples/{name}/");
    let sol = format!("solutions/{name}/");
    let parent = w
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    ensure!(
        w.symlink_metadata().is_err()
            && !w.components().any(|c| c == std::path::Component::ParentDir)
            && w.file_name().is_some(),
        "existing or unsafe output"
    );
    let source = tempfile::Builder::new()
        .prefix("rib-source-")
        .tempdir_in(parent)?;
    copy(&prefix, source.path())?;
    if name == "rust-dispatch" {
        cross::worked(source.path(), w)?;
    } else {
        init(source.path(), w, language, "port-one-slice")?;
    }
    let source = source.keep();
    for p in ["contracts.json", "contract.md", "review.json"] {
        write(w, &format!("artifacts/{p}"), asset(&format!("{sol}{p}"))?)?
    }
    assess(w, vec![], Some(&w.join("artifacts/review.json")))?;
    copy(&format!("{sol}fixtures/"), &w.join("fixtures"))?;
    let c = contract(w)?;
    let src = tempfile::tempdir()?;
    let d = src.path();
    copy(&prefix, d)?;
    let (exe, args): (_, &[&str]) = match language {
        "rust" => {
            build(
                d,
                &rt,
                &["--edition=2021", "--test", "main.rs", "-o", "tests"],
            )?;
            build(d, &d.join("tests"), &[])?;
            build(d, &rt, &["--edition=2021", "main.rs", "-o", "original"])?;
            (d.join("original"), &[])
        }
        "go" => {
            build(d, &rt, &["test", "main.go", "main_test.go"])?;
            build(d, &rt, &["build", "-o", "original", "main.go"])?;
            (d.join("original"), &[])
        }
        _ => {
            build(d, &rt, &["-B", "test_order.py"])?;
            (rt, &["-B", "main.py"])
        }
    };
    for case in &c.cases {
        capture(w, "source", d, &exe, args, case)?
    }
    let mut tools = json!({"schema_version":1,"runtime":version,"blood":null,"source":if language=="python"{json!(["python3","-B","main.py"])}else{json!(["./original"])},"target":["./app"],"environment":{"LC_ALL":"C","HOME":"temporary","BLOOD_TOOLCHAIN":"local","BLOOD_OFFLINE":"1","GOPROXY":"off","GOTOOLCHAIN":"local","GOENV":"off","GOCACHE":"temporary","BLOOD_CACHE_DIR":"isolated","BLOOD_TOOLCHAIN_AUTO":"0","BLOOD_CALLS":"off"},"tests":{"source":"passed","blood":"not run"}});
    put(w, "captures/repaired/tools.json", tools.clone())?;
    baseline(w, "repaired", true)?;
    if name != "rust-dispatch" {
        write(
            w,
            "artifacts/plan.md",
            format!(
                "# {name}\n\nUse the captured source batch and contract. Compare one process at a time with rewrite-in-blood verify . and roll back by invoking the original.\n"
            ),
        )?;
    }
    let compiler = probe("blood")?;
    ensure!(
        capture_compiler(&compiler)?,
        "blocked: incompatible Blood {compiler}"
    );
    let blood = tool("blood")?;
    let temp = tempfile::tempdir()?;
    let d = temp.path();
    copy(&format!("{sol}blood/"), d)?;
    let main = content(&format!("{sol}blood/main.blood"))?;
    ensure!(main.matches(right).count() == 1, "mutation site");
    tools["blood"] = json!(compiler);
    let mut failure = Value::Null;
    for broken in [true, false] {
        let text = if broken {
            main.replace(right, wrong)
        } else {
            main.to_owned()
        };
        write(d, "main.blood", &text)?;
        write(w, "blood/main.blood", &text)?;
        write(w, "blood/package.blood", read(d, "package.blood")?)?;
        if !broken {
            let tests = build(d, &blood, &["test"])?;
            ensure!(
                tests.contains("passed=1"),
                "blocked: no passing Blood test {tests}"
            );
            tools["tests"]["blood"] = json!(tests);
            build(d, &blood, &["check"])?;
            build(d, &blood, &["lint"])?;
        }
        build(d, &blood, &["build", "-o", "app"])?;
        tools["binary_sha256"] = json!(hash(fs::read(d.join("app"))?));
        for case in c
            .cases
            .iter()
            .filter(|case| case.id == "tie")
            .chain(c.cases.iter().filter(|case| case.id != "tie"))
        {
            capture(w, "target", d, &d.join("app"), &[], case)?
        }
        put(w, "captures/repaired/tools.json", tools.clone())?;
        if broken {
            fs::rename(w.join("captures/repaired"), w.join("captures/negative"))?;
            write(w, "artifacts/history/negative.blood", text)?;
            for case in &c.cases {
                for file in ["stdin", "stdout", "stderr", "exit.json"] {
                    let suffix = format!("source/{}/{file}", case.id);
                    write(
                        w,
                        &format!("captures/repaired/{suffix}"),
                        read(w, &format!("captures/negative/{suffix}"))?,
                    )?;
                }
            }
            put(w, "captures/repaired/tools.json", tools.clone())?;
            let summary = seal(w, "negative", "curated native execution")?;
            failure = summary["failures"]
                .as_array()
                .unwrap()
                .iter()
                .find(|v| {
                    v["case"] == "tie"
                        && v["property"] == property
                        && v["difference"]["field"] == "stdout"
                        && v["source_exit"] == 0
                        && v["target_exit"] == 0
                })
                .context("negative control missed intended property")?
                .clone();
        }
    }
    seal(w, "repaired", "curated native execution")?;
    let result = verify(w)?;
    report(w)?;
    Ok(
        json!({"mode":"fresh curated native execution","source":source,"negative":failure,"repaired":result["summary"]}),
    )
}

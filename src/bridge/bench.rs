use super::*;
use std::collections::BTreeSet;

// Materialize one queue with distinct order identities across repetitions.
fn queue(size: usize) -> Result<Vec<Case>> {
    let suite = cases()?;
    let mut q = vec![];
    for i in 0..size {
        let mut c = suite[i % suite.len()].clone();
        c.1.push_str(&(i / suite.len()).to_string());
        q.push(c);
    }
    Ok(q)
}
fn batch(dir: &Path) -> Result<Binding> {
    copy("solutions/bridge/lease/", dir)?;
    let source = content("solutions/bridge/lease/main.blood")?
        .replace("257", "131073")
        .replace("<= 256", "<= 131072")
        .replace("if solve(text)", "if batch(text)");
    write(
        dir,
        "main.blood",
        source + content("solutions/bridge/batch.blood")?,
    )?;
    let blood = tool("blood")?;
    ensure!(
        compiler(dir, &blood)?["version"] == pin()?.compiler,
        "blocked: compiler pin"
    );
    build(dir, &blood, &["build", "-o", "app"])?;
    let path = dir.join("app");
    Ok(Binding {
        sha: digest(&path)?,
        path,
    })
}
fn trial(mode: &str, b: &Binding, q: &[Case]) -> Value {
    let mut delivered = BTreeSet::new();
    let mut effects = vec![];
    let mut output = vec![];
    let mut n = Counts::default();
    let start = Instant::now();
    let result = (|| -> Result<()> {
        let mut lines = vec![];
        if mode == "batch" {
            b.check()?;
            let input = q
                .iter()
                .enumerate()
                .map(|(i, c)| encode(i, c.2))
                .collect::<Vec<_>>()
                .join("\n");
            n.launch_attempts += 1;
            n.bytes += input.len();
            let o = process::batch(&b.path, input.as_bytes())?;
            n.bytes += o.out.len();
            ensure!(o.state == "exit", "{}", o.state);
            ensure!(
                o.code == Some(0) && o.err.is_empty() && o.out.ends_with(b"\n"),
                "invalid batch"
            );
            lines = o
                .out
                .split_inclusive(|b| *b == b'\n')
                .map(Vec::from)
                .collect();
            ensure!(lines.len() == q.len(), "missing responses")
        }
        for (id, (_, order, x, want, commit)) in q.iter().enumerate() {
            let s = match mode {
                "original" => n.direct(*x),
                "shadow" => {
                    n.shadow_attempts += 1;
                    let s = n.direct(*x);
                    if n.remote(b, id, *x)? != s {
                        n.disagreement += 1;
                        bail!("mismatch")
                    }
                    n.agreement += 1;
                    s
                }
                "candidate" => n.remote(b, id, *x)?,
                _ => {
                    ensure!(
                        lines[id] == format!("{}\n", response(id, want)).as_bytes(),
                        "mismatch"
                    );
                    want.as_str()
                }
            };
            ensure!(s == want, "mismatch");
            output.push(s);
            let changed = s == "on-time" && delivered.insert(order);
            ensure!(changed == *commit, "mismatch");
            if changed {
                effects.push((id, order, x[0], x[3]))
            }
        }
        Ok(())
    })();
    let ns = start.elapsed().as_nanos() as u64;
    let error = result.err().map(|e| e.to_string());
    json!({"mode":mode,"ns":ns,"requests":q.len(),"successes":output.len(),"processes":n.launch_attempts,"bytes":n.bytes,"fallbacks":0,"timeouts":usize::from(error.as_deref()==Some("timeout")),"mismatches":usize::from(error.as_deref()==Some("mismatch")),"error":error,"visible":hash(serde_json::to_vec(&(output,effects)).unwrap())})
}
pub(super) fn bench(p: Pilot, full: bool) -> Result<Value> {
    let sizes: &[usize] = if full { &[1, 10, 100, 1000] } else { &[1, 10] };
    let count = if full { 9 } else { 5 };
    let estimate = (2 * sizes.iter().sum::<usize>() + sizes.len()) * (count + 1);
    eprintln!("Up to {estimate} measured and warmup processes. Ctrl-C cancels.");
    let d = tempfile::tempdir()?;
    let batch = batch(d.path())?;
    let b = p.binding.context("missing binding")?;
    let mut profiles = vec![];
    for &size in sizes {
        let q = queue(size)?;
        let mut rows = vec![];
        let mut order = ["original", "shadow", "candidate", "batch"];
        for round in 0..=count {
            for mode in order {
                let mut row = trial(mode, if mode == "batch" { &batch } else { &b }, &q);
                row["warmup"] = json!(round == 0);
                rows.push(row);
            }
            order.reverse();
        }
        let mut summary = json!({});
        let mut base = 0;
        for mode in ["original", "shadow", "candidate", "batch"] {
            let mut values = rows
                .iter()
                .filter(|r| {
                    r["mode"] == mode
                        && r["error"].is_null()
                        && r["warmup"] == false
                        && r["visible"] == rows[0]["visible"]
                })
                .filter_map(|r| r["ns"].as_u64())
                .collect::<Vec<_>>();
            values.sort_unstable();
            if !values.is_empty() {
                let median = values[values.len() / 2];
                if mode == "original" {
                    base = median
                }
                summary[mode] = json!({"n":values.len(),"median_ns":median,"max_ns":values.last(),"per_second":size as f64*1e9/median as f64,"overhead_ns":median as i64-base as i64,"ratio":median as f64/base as f64})
            }
        }
        profiles.push(json!({"size":size,"trials":rows,"summary":summary}));
    }
    Ok(
        json!({"schema_version":1,"caller":host()?,"platform":[std::env::consts::ARCH,std::env::consts::OS],"debug_assertions":cfg!(debug_assertions),"artifact":b.sha,"batch":batch.sha,"batch_source":hash(read(d.path(),"main.blood")?),"process_budget":estimate,"profiles":profiles,"memo":"Keep the direct call for this small rule. Batch is a separate comparison only. Inspect errors, maximum and sample size before interpreting ratios."}),
    )
}

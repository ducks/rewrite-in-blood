//! Differential probes for explicitly trusted integer-vector adapters.
use super::*;
use std::collections::BTreeSet;

#[derive(clap::Args)]
pub struct Options {
    /// Directory containing discovery.json (data only)
    directory: PathBuf,
    #[arg(long, default_value_t = 128)]
    budget: usize,
    #[arg(long, default_value_t = 42)]
    seed: u64,
    /// Reviewed executable reading a JSON integer array on stdin
    #[arg(long, requires_all=["target","output"])]
    source: Option<PathBuf>,
    /// Reviewed candidate executable with the same wire format
    #[arg(long, requires = "source")]
    target: Option<PathBuf>,
    /// New private evidence directory
    #[arg(long, requires = "source")]
    output: Option<PathBuf>,
    /// Replay a previous regression.json in place of generation
    #[arg(long, requires = "source")]
    replay: Option<PathBuf>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(untagged)]
enum Contract {
    Bounded { parameters: Vec<Parameter> },
    Typed { signature: String },
}

fn signature_params(signature: &str) -> Result<Vec<Parameter>> {
    signature
        .split(',')
        .map(|param| {
            let (name, ty) = param.split_once(':').context("expected name: type")?;
            let (min, max) = match ty.trim() {
                "i8" => (i8::MIN as i64, i8::MAX as i64),
                "i16" => (i16::MIN as i64, i16::MAX as i64),
                "i32" => (i32::MIN as i64, i32::MAX as i64),
                "i64" => (i64::MIN, i64::MAX),
                "u8" => (0, u8::MAX as i64),
                "u16" => (0, u16::MAX as i64),
                "u32" => (0, u32::MAX as i64),
                _ => bail!("unsupported parameter type"),
            };
            Ok(Parameter {
                name: name.trim().into(),
                min,
                max,
            })
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Parameter {
    name: String,
    min: i64,
    max: i64,
}

impl Parameter {
    fn bound(&self, x: i64) -> i64 {
        x.clamp(self.min, self.max)
    }
    fn sample(&self, state: &mut u64) -> i64 {
        // SplitMix64 with a fixed sequence across platforms.
        *state = state.wrapping_add(0x9e3779b97f4a7c15);
        let mut x = *state;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        let width = self.max as i128 - self.min as i128 + 1;
        (self.min as i128 + (x ^ (x >> 31)) as i128 % width) as i64
    }
}

type Case = Vec<i64>;
fn generate(params: &[Parameter], budget: usize, mut seed: u64) -> Vec<Case> {
    let mut seen = BTreeSet::new();
    let mut cases = vec![];
    let mut add = |row: Case| {
        if cases.len() < budget && seen.insert(row.clone()) {
            cases.push(row)
        }
        cases.len() == budget
    };
    let base: Case = params.iter().map(|p| p.bound(0)).collect();
    add(base.clone());
    for (i, p) in params.iter().enumerate() {
        for x in [
            p.min,
            p.max,
            -1,
            1,
            p.min.saturating_add(1),
            p.max.saturating_sub(1),
        ] {
            let mut row = base.clone();
            row[i] = p.bound(x);
            if add(row) {
                return cases;
            }
        }
    }
    for hi in [false, true] {
        add(params
            .iter()
            .map(|p| if hi { p.max } else { p.min })
            .collect());
    }
    for k in 0..budget * 16 {
        let mut row: Case = params.iter().map(|p| p.sample(&mut seed)).collect();
        if params.len() > 1 && k % 2 == 0 {
            let i = (k / 2) % params.len();
            let j = (i + 1 + k / (2 * params.len()) % (params.len() - 1)) % params.len();
            let offset = [0, -1, 1][(k / 2) % 3];
            row[j] = params[j].bound(row[i].saturating_add(offset));
        }
        if add(row) {
            return cases;
        }
    }
    // Deterministic completion even for tiny or highly skewed domains.
    let mut row: Case = params.iter().map(|p| p.min).collect();
    loop {
        if add(row.clone()) {
            break;
        }
        let Some(i) = params.iter().enumerate().position(|(i, p)| row[i] < p.max) else {
            break;
        };
        row[i] += 1;
        for j in 0..i {
            row[j] = params[j].min;
        }
    }
    cases
}

fn compare(source: &Path, target: &Path, row: &Case) -> Result<Option<Value>> {
    let bytes = serde_json::to_vec(row)?;
    let run = |exe: &Path| -> Result<process::Output> {
        let o = process::batch(exe, &bytes)?;
        ensure!(
            o.state == "exit" && o.code == Some(0),
            "incomplete adapter run: {} {:?}",
            o.state,
            o.code
        );
        Ok(o)
    };
    let a = run(source)?;
    let b = run(target)?;
    let field = if a.out != b.out {
        "stdout"
    } else if a.err != b.err {
        "stderr"
    } else {
        return Ok(None);
    };
    Ok(Some(
        json!({"field":field,"source":hash(if field=="stdout"{a.out}else{a.err}),"target":hash(if field=="stdout"{b.out}else{b.err})}),
    ))
}

fn shrink(
    params: &[Parameter],
    mut row: Case,
    mut fails: impl FnMut(&Case) -> Result<bool>,
) -> Result<Case> {
    let mut remaining = 64;
    loop {
        let old = row.clone();
        for (i, p) in params.iter().enumerate() {
            let x = row[i];
            for v in [0, x.signum(), x / 2, x - x.signum()] {
                let v = p.bound(v);
                if v.unsigned_abs() >= x.unsigned_abs() {
                    continue;
                }
                if remaining == 0 {
                    return Ok(row);
                }
                remaining -= 1;
                let mut trial = row.clone();
                trial[i] = v;
                if fails(&trial)? {
                    row = trial;
                    break;
                }
            }
        }
        if row == old {
            return Ok(row);
        }
    }
}

pub fn run(opts: Options) -> Result<Value> {
    use std::os::unix::fs::DirBuilderExt;
    ensure!((1..=4096).contains(&opts.budget), "budget outside 1..4096");
    let raw = fs::read(opts.directory.join("discovery.json"))?;
    let p = match serde_json::from_slice(&raw)? {
        Contract::Bounded { parameters } => parameters,
        Contract::Typed { signature } => signature_params(&signature)?,
    };
    let mut names = BTreeSet::new();
    ensure!(
        (1..=8).contains(&p.len())
            && p.iter()
                .all(|v| v.min <= v.max && !v.name.trim().is_empty() && names.insert(&v.name)),
        "invalid parameter signature"
    );
    let rows = if let Some(path) = &opts.replay {
        let rows: Vec<Case> = serde_json::from_slice(&fs::read(path)?)?;
        ensure!(
            !rows.is_empty()
                && rows.len() <= 4097
                && rows
                    .iter()
                    .all(|r| r.len() == p.len() && r.iter().zip(&p).all(|(&x, b)| x == b.bound(x))),
            "invalid regression cases"
        );
        rows
    } else {
        generate(&p, opts.budget, opts.seed)
    };
    let mut report = json!({"version":VERSION,"contract":hash(raw),"seed":opts.seed,"replay":opts.replay.is_some(),"inputs":rows});
    let (Some(source), Some(target), Some(dir)) = (opts.source, opts.target, opts.output) else {
        return Ok(report);
    };
    let source = source.canonicalize()?;
    let target = target.canonicalize()?;
    ensure!(
        source.is_file() && target.is_file(),
        "expected executable files"
    );
    fs::DirBuilder::new().mode(0o700).create(&dir)?;
    let mut failures = vec![];
    let mut regression = vec![];
    for row in &rows {
        if let Some(diff) = compare(&source, &target, row)? {
            regression.push(row.clone());
            failures.push(json!({"input":row,"difference":diff}));
        }
    }
    if let Some(first) = failures.first() {
        let reduced = shrink(&p, regression[0].clone(), |r| {
            Ok(compare(&source, &target, r)?
                .is_some_and(|d| d["field"] == first["difference"]["field"]))
        })?;
        let diff = compare(&source, &target, &reduced)?.context("unstable disagreement")?;
        ensure!(
            diff["field"] == first["difference"]["field"],
            "unstable channel"
        );
        report["reduced"] = json!({"input":reduced,"difference":diff});
        if !regression.contains(&reduced) {
            regression.push(reduced)
        }
        fs::write(
            dir.join("regression.json"),
            serde_json::to_vec(&regression)?,
        )?;
    }
    report["compared"] = json!(rows.len());
    report["failures"] = json!(failures);
    fs::write(dir.join("report.json"), serde_json::to_vec_pretty(&report)?)?;
    ensure!(
        failures.is_empty(),
        "mismatch in {} of {} inputs, see report.json and regression.json",
        failures.len(),
        rows.len()
    );
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn param(min: i64, max: i64) -> Parameter {
        Parameter {
            name: "test".into(),
            min,
            max,
        }
    }
    #[test]
    fn typed_ranges() -> Result<()> {
        let p = signature_params("a: i32, b: u8")?;
        assert_eq!(p[0].min, i32::MIN as i64);
        assert_eq!(p[1].max, 255);
        assert!(signature_params("x: f64").is_err());
        assert!(
            serde_json::from_str::<Contract>(r#"{"signature":"x: i8","command":"foo"}"#).is_err()
        );
        Ok(())
    }
    #[test]
    fn seeded_and_bounded() {
        let p = [param(i64::MIN, i64::MAX), param(-8, 8)];
        let rows = generate(&p, 128, 12);
        assert_eq!(rows, generate(&p, 128, 12));
        assert_ne!(rows, generate(&p, 128, 13));
        assert_eq!(rows.iter().collect::<BTreeSet<_>>().len(), 128);
        assert!(rows.iter().all(|r| (-8..=8).contains(&r[1])));
        assert!(rows.contains(&vec![i64::MIN, 0]));
        assert_eq!(generate(&[param(3, 4), param(-2, -1)], 128, 0).len(), 4);
    }
    #[test]
    fn bounded_reduction() -> Result<()> {
        let p = [param(-100, 100), param(1, 10)];
        assert_eq!(shrink(&p, vec![-96, 9], |x| Ok(x[0] < -4))?, vec![-5, 1]);
        Ok(())
    }
    #[test]
    fn regression_round_trip() -> Result<()> {
        let d = tempfile::tempdir()?;
        let root = d.path();
        fs::write(
            root.join("discovery.json"),
            r#"{"parameters":[{"name":"n","min":1,"max":5}]}"#,
        )?;
        use std::os::unix::fs::PermissionsExt;
        let shell = process::tool("sh")?;
        let script = |name: &str, body: &str| -> Result<PathBuf> {
            let path = root.join(name);
            fs::write(&path, format!("#!{}\n{body}\n", shell.display()))?;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
            Ok(path)
        };
        let reference = script("reference", "printf yes")?;
        let different = script("different", "printf no")?;
        let broken = script("broken-adapter", "exit 1")?;
        let opts = |target: &Path, out: &str| Options {
            directory: root.into(),
            seed: 1,
            budget: 128,
            source: Some(reference.clone()),
            target: Some(target.into()),
            output: Some(root.join(out)),
            replay: None,
        };
        let err = run(opts(&different, "fail")).unwrap_err();
        assert!(err.to_string().starts_with("mismatch"), "{err:#}");
        let mut replay = opts(&reference, "pass");
        replay.replay = Some(root.join("fail/regression.json"));
        assert_eq!(run(replay)?["compared"], 5);
        assert!(run(opts(&reference, "pass")).is_err());
        assert!(
            run(opts(&broken, "broken"))
                .unwrap_err()
                .to_string()
                .starts_with("incomplete")
        );
        assert!(!root.join("broken/report.json").exists());
        Ok(())
    }
}

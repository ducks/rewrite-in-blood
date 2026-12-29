use super::*;
use std::collections::{BTreeMap, BTreeSet};
mod reduce;
mod regression;
pub(crate) mod run;
mod study;
use run::*;
const IDS: &[&str] = &["dns", "ranks", "top"];

#[derive(Subcommand)]
pub enum Command {
    /// Prepare an isolated BW-006 arm or inspect a simulated evaluation
    Eval {
        #[command(subcommand)]
        action: study::Eval,
    },
    /// Rebuild unchanged Blood against frozen original observations
    Recheck {
        #[arg(long)]
        baseline: PathBuf,
        #[arg(long)]
        toolchain: String,
        #[arg(long)]
        output: PathBuf,
    },
    /// Compare two saved runs without executing code
    Regression {
        #[command(subcommand)]
        action: regression::Regression,
    },
    /// Inspect or execute the embedded donor corpus
    Corpus {
        #[command(subcommand)]
        action: Corpus,
    },
    /// Read capability records and optionally validate local observations
    Compatibility {
        #[command(subcommand)]
        action: Lookup,
        #[arg(long, global = true)]
        run: Vec<PathBuf>,
    },
    /// Write an allowlisted file for downstream review
    Export {
        #[command(subcommand)]
        action: Export,
    },
}
#[derive(Subcommand)]
pub enum Corpus {
    /// Demonstrate a FIFO error and repair using Go and Blood
    Dispatch {
        #[arg(long)]
        output: PathBuf,
    },
    List,
    Show {
        id: String,
    },
    Run {
        id: String,
        #[arg(long)]
        output: PathBuf,
        #[arg(long)]
        negative: bool,
        #[arg(long, default_value = "blood")]
        toolchain: String,
    },
}
#[derive(Subcommand)]
pub enum Lookup {
    List,
    Search {
        query: String,
    },
    Show {
        id: String,
    },
    Matrix {
        #[arg(long)]
        from: String,
    },
    Validate,
}
#[derive(Subcommand)]
pub enum Export {
    Bloodwork {
        run: PathBuf,
        #[arg(long)]
        output: PathBuf,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Spec {
    schema_version: u8,
    id: String,
    repo: String,
    revision: String,
    symbol: String,
    caller: String,
    language: String,
    license: String,
    source_sha256: String,
    domain: String,
    excluded: String,
    fallback: String,
    properties: BTreeMap<String, String>,
    mutation: [String; 4],
    files: Vec<String>,
    cases: Vec<Case>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    property: String,
    input: String,
    expected: Option<String>,
    sha256: String,
    public: bool,
    seed: Option<u64>,
    generator: Option<String>,
}
impl Spec {
    fn file(&self, name: &str) -> Result<&'static str> {
        content(&format!("corpus/{}/{name}", self.id))
    }
    fn target(&self, negative: bool) -> Result<String> {
        let code = self.file("blood/main.blood")?;
        let [right, wrong, ..] = &self.mutation;
        ensure!(
            code.matches(right).count() == 1 && right != wrong,
            "invalid mutation"
        );
        Ok(if negative {
            code.replace(right, wrong)
        } else {
            code.into()
        })
    }
    fn identity(&self, negative: bool) -> Result<Value> {
        Ok(json!({
            "id": self.id,
            "revision": self.revision,
            "original": self.source_sha256,
            "adapter": hash(self.file("source/main.rs")?),
            "target": hash(self.target(negative)?),
            "package": hash(self.file("blood/package.blood")?),
            "cases": hash(json!(self.cases).to_string()),
            "contract": hash(self.file("contract.json")?),
            "negative": negative,
            "policy": "exact-v2: stdin bytes, exit, stdout, stderr, declared paths and bytes, literal oracle",
            "source_flags": ["--edition=2021","main.rs","-o","original"],
            "target_flags": ["build","-o","app"],
            "argv": [],
            "timeout_seconds": 5,
            "platform": format!("{}-{}",std::env::consts::ARCH,std::env::consts::OS)
        }))
    }
    fn validate(&self) -> Result<()> {
        ensure!(
            self.schema_version == 2
                && self.revision.len() == 40
                && self.revision.bytes().all(|b| b.is_ascii_hexdigit())
                && hash(self.file("source/original.rs")?) == self.source_sha256,
            "invalid provenance"
        );
        self.file("source/LICENSE")?;
        self.identity(true)?;
        let mut names = BTreeSet::new();
        ensure!(
            self.cases.len() >= 10
                && self.files.len() <= 1
                && self.files.iter().all(|x| x == "records.txt"),
            "invalid scope"
        );
        for c in &self.cases {
            if let Some(seed) = c.seed {
                let mut x = seed;
                let raw = (0..8)
                    .map(|_| {
                        x = (5 * x + 1) % 32;
                        format!("{x}\n")
                    })
                    .collect::<String>();
                ensure!(
                    c.generator.as_deref() == Some("lcg-v1") && raw == c.input,
                    "generator drift"
                );
            }
            ensure!(
                token(&c.id)
                    && names.insert(&c.id)
                    && self.properties.contains_key(&c.property)
                    && hash(&c.input) == c.sha256,
                "invalid case {}",
                c.id
            );
        }
        ensure!(
            self.properties.iter().all(|(p, v)| token(p)
                && !v.is_empty()
                && self.cases.iter().any(|c| &c.property == p))
                && self.cases.iter().any(|c| c.id == self.mutation[3]
                    && c.property == self.mutation[2]
                    && c.expected.is_some()),
            "missing property or witness"
        );
        Ok(())
    }
}
fn token(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}
fn spec(id: &str) -> Result<Spec> {
    ensure!(IDS.contains(&id), "unknown specimen");
    let s: Spec = serde_json::from_slice(asset(&format!("corpus/{id}/contract.json"))?)?;
    ensure!(s.id == id, "wrong specimen");
    s.validate()?;
    Ok(s)
}
pub(crate) fn fresh(p: &Path) -> Result<()> {
    ensure!(
        p.file_name().is_some() && !p.components().any(|x| x == std::path::Component::ParentDir),
        "unsafe output"
    );
    let mut path = PathBuf::new();
    for c in p.components() {
        path.push(c);
        ensure!(!path.is_symlink(), "symlink output");
    }
    fs::create_dir(p).context("need a fresh output under an existing directory")
}
pub fn report(w: &Path) -> Result<Value> {
    let r = load(w)?;
    let s = spec(string(&r["identity"], "id")?)?;
    Ok(
        json!({"mode":"offline replay","run":r,"scope":s.domain,"excluded":s.excluded,
      "promises":s.properties,"fallback":s.fallback,"origin":"local observations, unauthenticated"}),
    )
}
pub fn verify(w: &Path) -> Result<Value> {
    let data = report(w)?;
    ensure!(
        data["run"]["checks"] != "failed",
        "blocked: target checks failed, inspect build.json and individual cases"
    );
    ensure!(
        data["run"]["properties"]
            .as_object()
            .unwrap()
            .values()
            .all(|v| v == "matches_tested_cases"),
        "mismatch or contract conflict, inspect report {}",
        w.display()
    );
    Ok(data)
}
pub fn registry(action: Lookup, paths: Vec<PathBuf>) -> Result<Value> {
    let mut runs = BTreeMap::new();
    for path in paths {
        runs.insert(
            path.clone(),
            load(&path).with_context(|| {
                format!(
                    "stale, incomplete or invalid evidence at {}",
                    path.display()
                )
            })?,
        );
    }
    let mut records = BTreeMap::new();
    for id in IDS {
        let s = spec(id)?;
        for (prop, promise) in &s.properties {
            let key = format!("{id}.{prop}");
            let mut history = vec![];
            let mut outcomes = BTreeMap::<String, BTreeSet<String>>::new();
            for (path, r) in &runs {
                if r["identity"]["id"] != *id || r["identity"]["negative"] != false {
                    continue;
                }
                let verdict = &r["properties"][prop];
                let compiler = &r["compiler"];
                outcomes
                    .entry(
                        json!([
                            compiler["version"],
                            compiler["sha256"],
                            r["identity"]["platform"]
                        ])
                        .to_string(),
                    )
                    .or_default()
                    .insert(verdict.to_string());
                history.push(json!({
                    "run": path,
                    "compiler": compiler,
                    "platform": r["identity"]["platform"],
                    "outcome": verdict,
                    "freshness": "current",
                    "replay":  ["rewrite-in-blood","report",path],
                }));
            }
            let cases = s
                .cases
                .iter()
                .filter(|c| c.property == *prop)
                .map(|c| &c.id)
                .collect::<Vec<_>>();
            let row = json!({
                "schema_version": 2,
                "capability": key,
                "specimen": id,
                "property": prop,
                "promise": promise,
                "language": s.language,
                "repo": s.repo,
                "revision": s.revision,
                "operation": s.symbol,
                "strategy": "custom",
                "target": format!("corpus/{id}/blood/main.blood"),
                "domain": s.domain,
                "excluded": s.excluded,
                "fallback": s.fallback,
                "case_count": cases.len(),
                "cases": cases,
                "digest": s.identity(false)?["cases"],
                "evidence": if history.is_empty(){"documented"}else{"observed"},
                "freshness": if history.is_empty(){"missing"}else{"current for recorded identities"},
                "history": history,
                "conflict": outcomes.values().any(|v|v.len()>1),
                "reproduce": format!("rewrite-in-blood corpus run {id} --output NEW"),
            });
            ensure!(records.insert(key, row).is_none(), "ambiguous capability");
        }
    }
    Ok(match action {
        Lookup::Validate => json!({"valid":true,"records":records.len()}),
        Lookup::Show { id } => records.remove(&id).context("use exact specimen.PROPERTY")?,
        _ => Value::Array(
            records
                .into_values()
                .filter(|r| match &action {
                    Lookup::Search { query } => {
                        r.to_string().to_lowercase().contains(&query.to_lowercase())
                    }
                    Lookup::Matrix { from } => r["language"] == *from,
                    _ => true,
                })
                .collect(),
        ),
    })
}
fn public(r: &Value) -> Value {
    json!({
        "schema_version": 2,
        "study": "BW-006",
        "specimen": r["identity"]["id"],
        "revision": r["identity"]["revision"],
        "cases_sha256": r["identity"]["cases"],
        "target_sha256": r["identity"]["target"],
        "negative": r["identity"]["negative"],
        "scope": "embedded cases only",
        "properties": r["properties"],
        "compiler_sha256": r["compiler"]["sha256"],
        "model": null,
        "tokens": null,
        "cost": null,
        "measurements": study::measurements(),
    })
}
pub fn dispatch(cmd: Command) -> Result<Value> {
    Ok(match cmd {
        Command::Eval { action } => study::apply(action)?,
        Command::Recheck {
            baseline,
            toolchain,
            output,
        } => regression::recheck(&baseline, &output, &toolchain)?,
        Command::Regression {
            action:
                regression::Regression::Report {
                    baseline,
                    candidate,
                },
        } => regression::report_pair(&baseline, &candidate)?,
        Command::Corpus { action } => match action {
            Corpus::Dispatch { output } => reduce::dispatch_demo(&output)?,
            Corpus::List => json!(IDS),
            Corpus::Show { id } => json!(spec(&id)?),
            Corpus::Run {
                id,
                output,
                negative,
                toolchain,
            } => {
                let s = spec(&id)?;
                fresh(&output)?;
                let r = live(&s, &output, negative, &toolchain, None)?;
                if negative {
                    let witness = &r["cases"][&s.mutation[3]];
                    ensure!(
                        witness["assessment"] == "candidate_regression"
                            && witness["target"]["exit"]["code"] == 0,
                        "mismatch: expected behavioral mutation was not demonstrated"
                    );
                } else {
                    verify(&output)?;
                }
                r
            }
        },
        Command::Compatibility { action, run } => registry(action, run)?,
        Command::Export {
            action: Export::Bloodwork { run, output },
        } => {
            let data = public(&load(&run)?);
            study::validate(&data)?;
            fresh(&output)?;
            put(&output, "bw006.json", data.clone())?;
            data
        }
    })
}

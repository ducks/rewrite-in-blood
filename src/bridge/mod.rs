//! Local pilot. Only CLI arguments and the owned demo bind executables.
use super::*;
use crate::donor::run::{compiler, digest, verdict};
use crate::examples::{build, copy, save};
use crate::process::{Output, request, tool};
use std::time::Instant;
mod bench;
mod experiment;
#[path = "../../examples/rust-lease/lib.rs"]
mod lease;
#[cfg(test)]
mod tests;
mod verify;
use verify::*;

#[derive(Subcommand)]
pub enum Command {
    /// Materialize the embedded Rust specimen and its Crossmatching plan offline
    Plan { output: PathBuf },
    /// Build both ports and exercise cutover, loss and rollback in a new directory
    Demo { output: PathBuf },
    /// Test an explicitly trusted local build without committing decisions
    Verify {
        plan: PathBuf,
        artifact: PathBuf,
        output: PathBuf,
    },
    /// Replay a verification without launching either program
    Report { verification: PathBuf },
    /// Check an external receipt and local evidence offline
    Check {
        verification: PathBuf,
        receipt: String,
    },
    /// Compare the real donor verdict helper in a disposable caller
    Experiment,
    /// Measure the verified artifact and a separate experimental batch build
    Bench {
        artifact: PathBuf,
        verification: PathBuf,
        receipt: String,
        #[arg(long)]
        full: bool,
    },
    /// Preserve the single-line lease CLI. JSON mode adds route evidence.
    Decide(Route),
    /// Apply the synthetic order queue once
    Run(Route),
    /// Run the original queue without opening evidence or an artifact
    Rollback,
}
#[derive(Clone, Copy, PartialEq, clap::ValueEnum, Serialize, Debug)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Original,
    Shadow,
    Candidate,
}
#[derive(clap::Args)]
pub struct Route {
    #[arg(long, value_enum, default_value = "original")]
    mode: Mode,
    #[arg(long)]
    artifact: Option<PathBuf>,
    /// SHA-256 of the reviewed executable for shadow
    #[arg(long)]
    sha256: Option<String>,
    #[arg(long)]
    verification: Option<PathBuf>,
    /// Independently retained verification.json SHA-256 for candidate
    #[arg(long)]
    receipt: Option<String>,
    #[arg(long)]
    fallback: bool,
}
type Case = (String, String, [u64; 4], String, bool);
fn cases() -> Result<Vec<Case>> {
    Ok(serde_json::from_slice(asset(
        "solutions/bridge/cases.json",
    )?)?)
}
fn original(x: [u64; 4]) -> &'static str {
    match lease::decide(x) {
        lease::Decision::OnTime => "on-time",
        lease::Decision::Stale => "stale",
        lease::Decision::Late => "late",
    }
}
fn encode(id: usize, [a, b, c, d]: [u64; 4]) -> String {
    format!(
        r#"{{"v":1,"id":{id},"op":"lease","active":{a},"reported":{b},"deadline":{c},"completed":{d}}}"#
    )
}
fn response(id: usize, s: &str) -> String {
    format!(r#"{{"v":1,"id":{id},"decision":"{s}"}}"#)
}
fn decode(id: usize, o: &Output) -> Result<&'static str> {
    ensure!(o.state == "exit", "{}", o.state);
    ensure!(o.code == Some(0), "nonzero");
    ["stale", "on-time", "late"]
        .into_iter()
        .find(|s| response(id, s).as_bytes() == o.out)
        .context("invalid-response")
}
fn clean(p: &Path) -> Result<PathBuf> {
    let mut path = std::env::current_dir()?;
    for c in p.components() {
        ensure!(c != std::path::Component::ParentDir, "blocked: traversal");
        path.push(c);
        ensure!(!path.is_symlink(), "blocked: symlink");
    }
    Ok(path)
}
struct Binding {
    path: PathBuf,
    sha: String,
}
impl Binding {
    fn check(&self) -> Result<()> {
        let p = clean(&self.path)?;
        ensure!(p.is_file(), "unavailable");
        ensure!(digest(&p)? == self.sha, "changed-artifact");
        Ok(())
    }
    fn call(&self, input: &[u8]) -> Result<Output> {
        self.check()?;
        request(&self.path, input)
    }
}
struct Pilot {
    mode: Mode,
    binding: Option<Binding>,
    fallback: bool,
}
fn rollback() -> Pilot {
    Pilot {
        mode: Mode::Original,
        binding: None,
        fallback: false,
    }
}
impl Route {
    fn select(self) -> Result<Pilot> {
        if self.mode == Mode::Original {
            return Ok(rollback());
        }
        ensure!(
            !self.fallback || self.mode == Mode::Candidate,
            "blocked: fallback requires verified candidate"
        );
        let path = clean(&self.artifact.context("blocked: supply --artifact")?)?;
        let sha = if self.mode == Mode::Candidate {
            authorize(
                &self
                    .verification
                    .context("blocked: supply --verification")?,
                &self.receipt.context("blocked: supply --receipt")?,
            )?
        } else {
            self.sha256.context("blocked: supply --sha256")?
        };
        ensure!(
            sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit()),
            "blocked: invalid digest"
        );
        Ok(Pilot {
            mode: self.mode,
            binding: Some(Binding { path, sha }),
            fallback: self.fallback,
        })
    }
}

#[derive(Default, Serialize)]
struct Counts {
    original_calls: usize,
    launch_attempts: usize,
    shadow_attempts: usize,
    agreement: usize,
    disagreement: usize,
    candidate_calls: usize,
    failures: usize,
    fallbacks: usize,
    bytes: usize,
}
impl Counts {
    fn direct(&mut self, x: [u64; 4]) -> &'static str {
        self.original_calls += 1;
        original(x)
    }
    fn remote(&mut self, b: &Binding, id: usize, x: [u64; 4]) -> Result<&'static str> {
        b.check()?;
        let wire = encode(id, x);
        self.launch_attempts += 1;
        self.bytes += wire.len();
        let o = request(&b.path, wire.as_bytes())?;
        self.bytes += o.out.len();
        decode(id, &o)
    }
}
fn route_one(
    p: &Pilot,
    n: &mut Counts,
    id: usize,
    x: &[u64; 4],
) -> Result<(Option<&'static str>, Value)> {
    let start = Instant::now();
    let direct = (p.mode != Mode::Candidate).then(|| n.direct(*x));
    if p.mode == Mode::Shadow {
        n.shadow_attempts += 1;
    }
    let remote = p.binding.as_ref().map(|b| n.remote(b, id, *x));
    let (decision, origin, outcome) = match (direct, remote.as_ref()) {
        (Some(s), None) => (Some(s), "rust", "original"),
        (Some(s), Some(Ok(t))) if s == *t => {
            n.agreement += 1;
            (Some(s), "rust", "agreement")
        }
        (Some(s), Some(Ok(_))) => {
            n.disagreement += 1;
            (Some(s), "rust", "disagreement")
        }
        (None, Some(Ok(t))) => {
            n.candidate_calls += 1;
            (Some(*t), "blood", "candidate")
        }
        (_, Some(Err(e))) => {
            n.failures += 1;
            if let Some(s) = direct {
                (Some(s), "rust", "uncovered")
            } else if p.fallback && e.to_string() != "changed-artifact" {
                n.fallbacks += 1;
                (Some(n.direct(*x)), "rust", "fallback")
            } else {
                (None, "none", "closed")
            }
        }
        _ => bail!("invalid route"),
    };
    let elapsed = start.elapsed().as_nanos();
    let event = json!({"id":id,"rust":direct,"blood":remote.as_ref().and_then(|r|r.as_ref().ok()),"reason":remote.as_ref().and_then(|r|r.as_ref().err()).map(ToString::to_string),"origin":origin,"outcome":outcome,"decision":decision,"ns":elapsed});
    Ok((decision, event))
}

// Parse before selecting any candidate. The original application accepts
// leading zeroes. The wire adapter canonicalizes them after range checks.
fn snapshot(data: &[u8]) -> Option<[u64; 4]> {
    if data.len() > 4096 {
        return None;
    }
    let text = std::str::from_utf8(data).ok()?;
    let mut fields = text.strip_suffix('\n').unwrap_or(text).split(' ');
    let mut values = [0; 4];
    for n in &mut values {
        let s = fields.next()?;
        if !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *n = s.parse::<u64>().ok().filter(|v| *v <= 999999)?;
    }
    fields.next().is_none().then_some(values)
}
fn decide(route: Route, machine: bool) -> Result<Value> {
    use std::io::Read;
    let mut data = vec![];
    std::io::stdin().take(4097).read_to_end(&mut data)?;
    let x = snapshot(&data).context("invalid")?;
    let p = route.select().context("blocked: selection")?;
    let mut counts = Counts::default();
    let (s, event) = route_one(&p, &mut counts, 0, &x)?;
    let answer = s.context("bridge closed")?;
    Ok(if machine {
        json!({"decision":answer,"mode":p.mode,"counts":counts,"event":event})
    } else {
        json!(answer)
    })
}
fn run(p: &Pilot, queue: &[Case]) -> Result<Value> {
    let mut delivered = std::collections::BTreeSet::new();
    let mut effects = vec![];
    let mut trace = vec![];
    let mut output = vec![];
    let mut n = Counts::default();
    let mut stopped = false;
    for (id, (name, order, x, expected, commit)) in queue.iter().enumerate() {
        let (decision, mut event) = route_one(p, &mut n, id, x)?;
        event["case"] = json!(name);
        trace.push(event);
        let Some(s) = decision else {
            stopped = true;
            break;
        };
        ensure!(s == expected, "mismatch: {name}");
        output.push(s);
        // The only commit point. A duplicate cannot enqueue another delivery.
        let changed = s == "on-time" && delivered.insert(order);
        ensure!(changed == *commit, "mismatch: effect {name}");
        if changed {
            effects.push(json!([id, order, x[0], x[3]]))
        }
    }
    Ok(
        json!({"mode":p.mode,"artifact":p.binding.as_ref().map(|b|&b.sha),"trace":trace,"counts":n,"closed":stopped,"unprocessed":queue.len()-trace.len(),"visible":{"stdout":output,"delivered":delivered,"effects":effects}}),
    )
}
fn select_candidate(w: &Path, path: &Path, receipt: &str) -> Result<Pilot> {
    Route {
        mode: Mode::Candidate,
        artifact: Some(path.into()),
        sha256: None,
        verification: Some(w.into()),
        receipt: Some(receipt.into()),
        fallback: false,
    }
    .select()
}
fn demo(w: &Path) -> Result<Value> {
    donor::fresh(w)?;
    for f in ["cases.json", "host.py"] {
        write(w, f, asset(&format!("solutions/bridge/{f}"))?)?;
    }
    let queue = cases()?;
    for name in ["overflow", "digits", "missing", "oversize"] {
        ensure!(
            lease::parse(asset(&format!("solutions/rust-lease/fixtures/{name}"))?).is_none(),
            "mismatch: invalid {name}"
        );
    }
    let before = host()?;
    let baseline = run(&rollback(), &queue)?;
    let root = w.join("plan");
    plan(&root)?;
    let blood = tool("blood")?;
    let mut stages = json!({});
    for stage in ["broken", "repaired"] {
        let d = tempfile::tempdir()?;
        copy("solutions/bridge/lease/", d.path())?;
        let code = read(d.path(), "main.blood")?;
        if stage == "broken" {
            write(
                d.path(),
                "main.blood",
                std::str::from_utf8(&code)?.replace("completed <=", "completed <"),
            )?;
        }
        let identity = compiler(d.path(), &blood)?;
        ensure!(
            identity["version"] == pin()?.compiler,
            "blocked: compiler pin"
        );
        build(d.path(), &blood, &["build", "-o", "app"])?;
        let path = clean(&w.join(stage))?;
        fs::copy(d.path().join("app"), &path)?;
        let sha = digest(&path)?;
        write(w, &format!("{stage}.blood"), read(d.path(), "main.blood")?)?;
        let shadow = run(
            &Pilot {
                mode: Mode::Shadow,
                binding: Some(Binding {
                    path: path.clone(),
                    sha: sha.clone(),
                }),
                fallback: false,
            },
            &queue,
        )?;
        ensure!(
            shadow["visible"] == baseline["visible"] && shadow["counts"]["failures"] == 0,
            "mismatch: shadow"
        );
        let v = w.join(format!("{stage}-verification"));
        let build = json!({"compiler":identity,"source":hash(read(d.path(),"main.blood")?),"args":["build","-o","app"]});
        let result = verify(&root, &path, &v, build)?;
        let receipt = string(&result, "receipt")?;
        let selected = select_candidate(&v, &path, receipt);
        stages[stage] = json!({"shadow":shadow,"verification":result,"selected":selected.is_ok()});
        if stage == "broken" {
            ensure!(
                selected.is_err()
                    && shadow["trace"][0]["outcome"] == "disagreement"
                    && result["supported"] == false,
                "missing negative control"
            );
            let wrong = if queue[0].2[3] < queue[0].2[2] {
                "on-time"
            } else {
                "late"
            };
            let observed = &shadow["trace"][0]["blood"];
            let conflict = verdict(
                observed == wrong,
                wrong == queue[0].3,
                observed == &queue[0].3,
            );
            ensure!(conflict == "contract_conflict", "missing shared error");
            stages["shared_error"] =
                json!({"case":queue[0].0,"mutated_rust":wrong,"blood":observed,"verdict":conflict});
            continue;
        }
        let mut p = selected?;
        let mut swapped = queue[3].2;
        swapped.swap(2, 3);
        let faulty =
            Counts::default().remote(p.binding.as_ref().context("missing binding")?, 3, swapped)?;
        ensure!(faulty != queue[3].3, "missing adapter fault");
        stages["swapped_fields"] = json!({"case":queue[3].0,"expected":queue[3].3,"blood":faulty});
        let live = run(&p, &queue)?;
        ensure!(
            live["counts"]["original_calls"] == 0 && live["visible"] == baseline["visible"],
            "mismatch: cutover"
        );
        let lost = w.join("offline");
        fs::rename(&path, &lost)?;
        let closed = run(&p, &queue);
        p.fallback = true;
        let fallback = run(&p, &queue);
        let back = run(&rollback(), &queue);
        fs::rename(lost, &path)?;
        let (closed, fallback, back) = (closed?, fallback?, back?);
        let after = host()?;
        ensure!(
            closed["closed"] == true
                && fallback["counts"]["fallbacks"] == queue.len()
                && fallback["visible"] == baseline["visible"]
                && back["visible"] == baseline["visible"]
                && back["counts"]["launch_attempts"] == 0
                && before == after,
            "rollback failed"
        );
        stages["candidate"] = live;
        stages["closed"] = closed;
        stages["fallback"] = fallback;
        stages["rollback"] = back;
        stages["after"] = json!(after);
    }
    stages["before"] = json!(before);
    stages["baseline"] = baseline;
    stages["schema_version"] = json!(1);
    stages["memo"] = json!(
        "Move only the lease comparison. Stale, bounds, ties, duplicate and malformed controls exercised. Selection and fallback remained local. Keep Rust pending cost measurements and workload review. Rollback made zero launches."
    );
    put(w, "demo.json", stages.clone())?;
    Ok(stages)
}
pub fn dispatch(cmd: Command, machine: bool) -> Result<Value> {
    match cmd {
        Command::Decide(route) => decide(route, machine),
        Command::Plan { output } => plan(&output),
        Command::Demo { output } => demo(&clean(&output)?),
        Command::Verify {
            plan,
            artifact,
            output,
        } => {
            let result = verify(
                &plan,
                &clean(&artifact)?,
                &output,
                json!({"origin":"operator supplied, build unknown"}),
            )?;
            ensure!(
                result["supported"] == true,
                "mismatch: see verification.json"
            );
            Ok(result)
        }
        Command::Report { verification } => report_saved(&verification),
        Command::Experiment => experiment::experiment(),
        Command::Check {
            verification,
            receipt,
        } => Ok(
            json!({"artifact":authorize(&verification,&receipt).context("blocked: verification")?,"python":hash(asset("solutions/bridge/host.py")?),"contract":hash(asset("solutions/bridge/cases.json")?)}),
        ),
        Command::Bench {
            artifact,
            verification,
            receipt,
            full,
        } => bench::bench(select_candidate(&verification, &artifact, &receipt)?, full),
        Command::Rollback => run(&rollback(), &cases()?),
        Command::Run(route) => {
            let r = run(&route.select().context("blocked: selection")?, &cases()?)?;
            ensure!(r["closed"] == false, "bridge closed: {r}");
            Ok(r)
        }
    }
}

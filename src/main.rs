use anyhow::{Context, Result, bail, ensure};
use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
mod bridge;
mod catalog;
mod cross;
mod discover;
mod donor;
mod evidence;
mod examples;
mod install;
#[derive(Subcommand)]
enum Example {
    List,
    Run {
        name: String,
        #[arg(long)]
        output: PathBuf,
    },
}
mod workspace;
use catalog::*;
use workspace::*;
fn hash(data: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(data))
}
const VERSION: &str = env!("CARGO_PKG_VERSION");
#[derive(Parser)]
#[command(
    version,
    about = "Scaffold and inspect migrations. Agents write Blood. No automatic translation."
)]
struct Cli {
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    cmd: Cmd,
}
#[derive(Subcommand)]
enum Cmd {
    /// Generate integer probes and optionally compare two trusted executables
    Discover(discover::Options),
    /// Pilot the reviewed lease decision locally
    Bridge {
        #[command(subcommand)]
        action: bridge::Command,
    },
    #[command(flatten)]
    Cross(cross::Command),
    #[command(flatten)]
    Donor(donor::Command),
    /// Install local discovery entries in an initialized migration workspace
    Install {
        workspace: PathBuf,
        #[arg(long, value_enum, default_value = "all")]
        agent: install::Agent,
    },
    /// Run only embedded, reviewed examples
    Example {
        #[command(subcommand)]
        action: Example,
    },
    /// Recompare saved bytes. Never execute the workspace
    Verify {
        workspace: PathBuf,
        #[arg(long)]
        history: Option<String>,
    },
    /// Seal a source-only baseline before porting
    Baseline {
        workspace: PathBuf,
        #[arg(long)]
        run: String,
    },
    /// Seal supplied captures under captures/RUN as unauthenticated observations
    Import {
        workspace: PathBuf,
        #[arg(long)]
        run: String,
    },
    /// Probe installed tools in isolation
    Doctor,
    /// Check catalog, optional upstream checkout and workspace
    Validate {
        workspace: Option<PathBuf>,
        #[arg(long)]
        upstream: Option<PathBuf>,
    },
    /// Show dependency graph and practices
    Tree,
    List,
    Show {
        name: String,
    },
    Guide {
        language: String,
    },
    /// Assemble ordered prerequisites, practices and optional official syntax
    Context {
        name: String,
        #[arg(long)]
        with: Vec<String>,
        #[arg(long)]
        from: Option<String>,
        #[arg(long)]
        official: bool,
        /// Verify a local copy of the pinned official bundle and include the skill
        #[arg(long)]
        upstream: Option<PathBuf>,
    },
    /// Create a separate draft workspace from metadata only
    Init {
        #[arg(long)]
        source: PathBuf,
        #[arg(long)]
        from: String,
        #[arg(long)]
        output: PathBuf,
        #[arg(long, default_value = "port-one-slice")]
        intent: String,
    },
    /// Snapshot declared files and evaluate reviewed features
    Assess {
        workspace: PathBuf,
        #[arg(long)]
        file: Vec<String>,
        #[arg(long)]
        review: Option<PathBuf>,
        #[arg(long, requires = "requirement")]
        capability: Option<String>,
        #[arg(long, requires = "capability")]
        requirement: Option<String>,
        #[arg(long, requires = "capability")]
        observation: Vec<PathBuf>,
    },
    /// Inspect established and missing evidence without running project code
    Status {
        workspace: PathBuf,
    },
    /// Resume at the earliest evidence gap
    Next {
        workspace: PathBuf,
    },
    /// Write a local review to artifacts/report.md
    Report {
        workspace: PathBuf,
    },
}
fn run(cmd: Cmd, machine: bool) -> Result<Value> {
    let c = catalog()?;
    Ok(match cmd {
        Cmd::Discover(opts) => discover::run(opts)?,
        Cmd::Bridge { action } => bridge::dispatch(action, machine)?,
        Cmd::Cross(cmd) => cross::dispatch(cmd)?,
        Cmd::Donor(cmd) => donor::dispatch(cmd)?,
        Cmd::Report { workspace: w } if w.join("run.json").exists() => donor::report(&w)?,
        Cmd::Verify {
            workspace: w,
            history: None,
        } if w.join("run.json").exists() => donor::verify(&w)?,
        Cmd::Validate {
            workspace: Some(w),
            upstream: None,
        } if w.join("run.json").exists() => donor::report(&w)?,
        Cmd::Install { workspace, agent } => install::install(&workspace, agent)?,
        Cmd::Example { action } => match action {
            Example::List => json!(examples::NAMES),
            Example::Run { name, output } => examples::run(&name, &output)?,
        },
        Cmd::Verify { workspace, history } => {
            if let Some(id) = history {
                evidence::historical(&workspace, &id)?
            } else {
                evidence::verify(&workspace)?
            }
        }
        Cmd::Baseline { workspace, run } => evidence::baseline(&workspace, &run, true)?,
        Cmd::Import { workspace, run } => {
            evidence::seal(&workspace, &run, "supplied captures, execution unverified")?
        }
        Cmd::Tree | Cmd::List => json!(c),
        Cmd::Show { name } => json!(content(&skill(&name))?),
        Cmd::Guide { language } => json!(content(&guide(&language)?)?),
        Cmd::Context {
            name,
            with,
            from,
            official,
            upstream: dir,
        } => {
            let mut paths = if name == "blood" {
                vec![]
            } else {
                c.context(&name, &with)?
            };
            if let Some(l) = from {
                paths.push(guide(&l)?)
            }
            if official || name == "blood" || dir.is_some() {
                upstream(dir.as_deref())?;
                paths.push("upstream/anomaly/skills/blood/SKILL.md".into())
            }
            let mut items = vec![];
            for p in paths {
                let body = content(&p)?;
                items.push(json!({"path":p,"sha256":hash(body),"body":body}))
            }
            json!(items)
        }
        Cmd::Validate {
            workspace,
            upstream: dir,
        } => {
            c.validate()?;
            donor::registry(donor::Lookup::Validate, vec![])?;
            if dir.is_some() {
                upstream(dir.as_deref())?
            }
            if let Some(w) = workspace {
                check(&w)?;
            }
            json!({"catalog":revision(),"assets":ASSETS.len(),"skills":c.skills.len(),"valid":true})
        }
        Cmd::Doctor => doctor()?,
        Cmd::Init {
            source,
            output,
            from,
            intent,
        } => init(&source, &output, &from, &intent)?,
        Cmd::Assess {
            workspace,
            file,
            review,
            capability,
            requirement,
            observation,
        } => {
            let lead = if let Some(id) = capability {
                let mut entry = donor::registry(donor::Lookup::Show { id }, observation)?;
                entry["required"] = json!(requirement);
                Some(entry)
            } else {
                None
            };
            assess_with(&workspace, file, review.as_deref(), lead)?
        }
        Cmd::Status { workspace } | Cmd::Next { workspace } => status(&workspace)?,
        Cmd::Report { workspace } => report(&workspace)?,
    })
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let machine = args.iter().any(|a| a == "--json");
    let kind = args
        .iter()
        .skip(1)
        .find(|s| *s != "--json")
        .map(String::as_str)
        .unwrap_or("help");
    let result = match Cli::try_parse_from(&args) {
        Ok(cli) => run(cli.cmd, machine).map_err(|e| {
            let msg = format!("{e:#}");
            (
                if msg == "invalid"
                    || [
                        "unknown skill",
                        "unsupported language",
                        "unknown example",
                        "invalid intent",
                    ]
                    .iter()
                    .any(|p| msg.starts_with(p))
                {
                    2
                } else if msg.starts_with("blocked") {
                    3
                } else if msg.starts_with("mismatch") {
                    4
                } else {
                    5
                },
                msg,
            )
        }),
        Err(e) if !e.use_stderr() => Ok(json!(e.to_string())),
        Err(e) => Err((2, e.to_string())),
    };
    match result {
        Ok(data) => {
            let output = if machine {
                json!({"schema_version":1,"kind":kind,"data":data}).to_string()
            } else if matches!(kind, "candidates" | "analyze")
                && let Some(summary) = cross::human(&data)
            {
                summary
            } else if kind == "context"
                && let Some(items) = data.as_array()
            {
                items
                    .iter()
                    .filter_map(|v| v["body"].as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                data.as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("{data:#}"))
            };
            if let Err(e) = writeln!(std::io::stdout().lock(), "{output}")
                && e.kind() != std::io::ErrorKind::BrokenPipe
            {
                eprintln!("output failed: {e}");
                std::process::exit(5)
            }
        }
        Err((code, message)) => {
            if machine {
                eprintln!(
                    "{}",
                    json!({"schema_version":1,"kind":"error","data":{"code":code,"message":message}})
                )
            } else {
                eprintln!("{message}")
            }
            std::process::exit(code)
        }
    }
}
mod process;
fn doctor() -> Result<Value> {
    let mut v = json!({"version":VERSION,"catalog":revision(),"local_guidance":upstream(None).is_ok(),"required_for_planning":[],"optional":"arf","example_requires":"matching blood, linker and selected source runtime"});
    for name in ["rustc", "python3", "go", "cc", "clang", "blood", "arf"] {
        v[name] = json!(process::probe(name).unwrap_or_else(|e| e.to_string()));
    }
    v["blood_match"] = json!(capture_compiler(string(&v, "blood")?)?);
    Ok(v)
}

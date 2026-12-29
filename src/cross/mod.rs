use super::*;
use std::collections::{BTreeMap as Map, BTreeSet as Set, VecDeque};
mod graph;
mod parse;
mod views;

#[derive(Subcommand)]
pub enum Command {
    /// Read syntax and manifests without running the project
    Analyze {
        source: PathBuf,
        #[arg(long)]
        output: PathBuf,
        #[command(flatten)]
        scope: Scope,
        #[arg(long)]
        annotations: Option<PathBuf>,
        #[arg(long)]
        run: Vec<PathBuf>,
    },
    /// Rank first experiments in a saved snapshot
    Candidates {
        analysis: PathBuf,
        #[arg(long, default_value_t = 5)]
        limit: usize,
    },
    Explain {
        analysis: PathBuf,
        id: String,
    },
    Graph {
        analysis: PathBuf,
        #[arg(long)]
        focus: String,
        #[arg(long,default_value="dot",value_parser=["dot","json"])]
        format: String,
    },
    /// Create a new draft migration workspace
    Plan {
        analysis: PathBuf,
        #[arg(long)]
        candidate: String,
        #[arg(long)]
        output: PathBuf,
    },
    Impact {
        before: PathBuf,
        after: PathBuf,
    },
}
#[derive(clap::Args, Serialize, Deserialize, Clone)]
pub struct Scope {
    #[arg(long,default_value="pilot",value_parser=["pilot","preserve-behavior","replace-dependency"])]
    goal: String,
    #[arg(long)]
    dependency: Option<String>,
    #[arg(long)]
    operation: Option<String>,
    #[arg(long)]
    component: Option<String>,
    #[arg(long, default_value = "unexpanded default configuration")]
    configuration: String,
    #[arg(long, default_value_t = 512)]
    max_files: usize,
    #[arg(long, default_value_t = 4194304)]
    max_bytes: usize,
    #[arg(long, default_value_t = 8192)]
    max_edges: usize,
    #[arg(long, default_value_t = 24)]
    max_depth: usize,
    #[arg(long)]
    explore: bool,
}
#[derive(Serialize, Deserialize, Default)]
struct Model {
    scope: Option<Scope>,
    parser: String,
    files: Map<String, String>,
    manifests: Map<String, Value>,
    gaps: Set<String>,
    excluded: Set<String>,
    symbols: Map<String, Symbol>,
    imports: Map<String, Map<String, String>>,
    groups: Vec<Vec<String>>,
    notes: Map<String, Value>,
    registry: Map<String, Value>,
}
#[derive(Serialize, Deserialize, Default)]
struct Symbol {
    path: String,
    lang: String,
    module: String,
    kind: String,
    public: bool,
    test: bool,
    line: usize,
    end: usize,
    signature: String,
    body: String,
    refs: Vec<Edge>,
}
#[derive(Serialize, Deserialize, PartialEq, Clone, Debug)]
struct Edge {
    line: usize,
    name: String,
    kind: String,
    certainty: String,
    target: String,
    reason: String,
    effect: Option<String>,
}
impl Model {
    fn objective(&self) -> &Scope {
        self.scope.as_ref().unwrap()
    }
    fn gap(&mut self, p: &str, why: &str) {
        self.gaps.insert(format!("{p}: {why}"));
    }
}
const POLICY: &str = "cross-1; tree-sitter 0.25.10 rust 0.24.0 python 0.25.0 go 0.25.0; source only; skip VCS, build, vendor, generated, symlinks";
fn digest<T: Serialize>(v: &T) -> Result<String> {
    Ok(hash(serde_json::to_vec(v)?))
}
fn scan(root: &Path, scope: Scope) -> Result<Model> {
    ensure!(
        scope.max_files <= 2048
            && scope.max_edges <= 20000
            && scope.max_bytes <= 16777216
            && scope.max_depth <= 64,
        "scan limits exceed hard caps"
    );
    let mut model = Model {
        scope: Some(scope.clone()),
        parser: POLICY.into(),
        ..Default::default()
    };
    let first = scope.component.as_deref().unwrap_or("");
    if !first.is_empty() {
        ensure!(
            safe(root, first)?.is_dir(),
            "component must be a relative directory"
        );
    }
    let mut queue = VecDeque::from([(first.to_string(), 0)]);
    let (mut count, mut bytes, mut edges, mut entries) = (0, 0, 0, 0);
    'scan: while let Some((dir, depth)) = queue.pop_front() {
        let Ok(list) = fs::read_dir(root.join(&dir)) else {
            model.gap(&dir, "unreadable directory");
            continue;
        };
        let mut names = Set::new();
        for entry in list {
            entries += 1;
            if entries > 20000 {
                model.gap(&dir, "directory entry limit");
                break 'scan;
            }
            match entry.ok().and_then(|e| e.file_name().into_string().ok()) {
                Some(n) if !n.contains('\\') && !n.chars().any(char::is_control) => {
                    names.insert(n);
                }
                _ => model.gap(&dir, "unreadable or unsafe name"),
            }
        }
        for name in names {
            let path = if dir.is_empty() {
                name.clone()
            } else {
                format!("{dir}/{name}")
            };
            let Ok(meta) = root.join(&path).symlink_metadata() else {
                model.gap(&path, "unreadable");
                continue;
            };
            if meta.is_symlink() {
                model.gap(&path, "symlink skipped");
                continue;
            }
            if matches!(
                name.as_str(),
                ".git"
                    | ".hg"
                    | ".svn"
                    | "target"
                    | "dist"
                    | "build"
                    | "node_modules"
                    | "vendor"
                    | ".venv"
                    | "__pycache__"
                    | ".blood"
                    | "generated"
                    | "result"
            ) || name.ends_with(".gen.go")
                || name.ends_with(".pb.go")
            {
                model.excluded.insert(path);
                continue;
            }
            if meta.is_dir() {
                if depth >= scope.max_depth {
                    model.gap(&path, "depth limit")
                } else {
                    queue.push_back((path, depth + 1))
                }
                continue;
            }
            let ext = name.rsplit('.').next().unwrap_or("");
            let lang = match ext {
                "rs" => "rust",
                "py" => "python",
                "go" => "go",
                _ if matches!(name.as_str(), "Cargo.toml" | "go.mod" | "pyproject.toml") => {
                    "manifest"
                }
                "md" | "txt" | "json" | "lock" | "toml" | "arf" | "png" | "gif" | "cast" => {
                    continue;
                }
                _ => {
                    if !matches!(name.as_str(), "LICENSE" | "Makefile") {
                        model.gap(&path, "unsupported")
                    }
                    continue;
                }
            };
            if count >= scope.max_files || bytes + meta.len() as usize > scope.max_bytes {
                model.gap(&path, "file or byte limit reached");
                break 'scan;
            }
            count += 1;
            bytes += meta.len() as usize;
            let Ok(data) = read(root, &path) else {
                model.gap(&path, "unreadable or over 1 MiB");
                continue;
            };
            model.files.insert(path.clone(), hash(&data));
            let Ok(text) = std::str::from_utf8(&data) else {
                model.gap(&path, "invalid UTF-8");
                continue;
            };
            if text
                .lines()
                .take(5)
                .any(|l| l.contains("Code generated") || l.contains("@generated"))
            {
                model.excluded.insert(path);
                continue;
            }
            if lang == "manifest" {
                if name == "go.mod" {
                    let module = text
                        .lines()
                        .find_map(|s| s.trim().strip_prefix("module "))
                        .map(|s| s.trim().trim_matches('"'));
                    if module.is_none() {
                        model.gap(&path, "malformed go.mod")
                    }
                    model.manifests.insert(path, json!({"module":module}));
                    continue;
                }
                match toml::from_str::<toml::Value>(text) {
                    Ok(v) => {
                        model.manifests.insert(path.clone(),json!({
                            "members": v.get("workspace").and_then(|w|w.get("members")),
                            "package": v.get("package").and_then(|p|p.get("name")),
                            "dependencies": v.get("dependencies").and_then(|d|d.as_table()).map(|t|t.keys().collect::<Vec<_>>()),
                        }));
                    }
                    Err(_) => model.gap(&path, "malformed manifest"),
                }
            } else {
                parse::file(&mut model, &path, lang, text, &mut edges)?;
            }
            if model.symbols.len() >= 3000 || edges >= scope.max_edges {
                model.gap(&path, "symbol or edge limit");
                break 'scan;
            }
        }
    }
    let mut excluded_imports = vec![];
    for (path, imports) in &model.imports {
        for import in imports.values() {
            if import
                .split("::")
                .any(|part| matches!(part, "generated" | "vendor" | "build" | "target"))
            {
                excluded_imports.push(format!(
                    "{path}: import {import} may enter excluded sources"
                ));
            }
        }
    }
    model.gaps.extend(excluded_imports);
    graph::resolve(&mut model);
    Ok(model)
}
fn bounds(root: &Path, out: &Path) -> Result<()> {
    let parent = out.parent().context("invalid destination")?;
    let mut p = PathBuf::new();
    let mut relative = false;
    for part in parent.components() {
        match part {
            std::path::Component::Normal(_) => relative = true,
            std::path::Component::ParentDir => ensure!(!relative, "output traversal"),
            _ => (),
        }
        p.push(part);
        ensure!(!p.is_symlink(), "symlink destination")
    }
    let dir = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    ensure!(
        !dir.canonicalize()?.starts_with(root)
            && out.file_name().is_some()
            && out.symlink_metadata().is_err(),
        "output exists or inside source"
    );
    Ok(())
}
fn analyze(
    src: &Path,
    out: &Path,
    scope: Scope,
    annotations: Option<PathBuf>,
    runs: Vec<PathBuf>,
) -> Result<Value> {
    ensure!(
        scope.goal != "replace-dependency"
            || scope
                .dependency
                .as_ref()
                .is_some_and(|d| !d.trim().is_empty()),
        "require --dependency"
    );
    ensure!(
        scope.goal != "preserve-behavior" || scope.operation.is_some(),
        "require --operation"
    );
    ensure!(
        !src.components()
            .scan(PathBuf::new(), |p, c| {
                p.push(c);
                Some(p.is_symlink())
            })
            .any(|b| b),
        "symlink source path"
    );
    ensure!(
        !src.is_symlink() && src.is_dir(),
        "expected source directory"
    );
    let root = src.canonicalize()?;
    bounds(&root, out)?;
    let mut m = scan(&root, scope)?;
    views::attach(&mut m, annotations, runs)?;
    let key = digest(&m)?;
    ensure!(
        serde_json::to_vec(&m)?.len() < 12 * 1024 * 1024,
        "analysis too large; narrow --component"
    );
    let result = views::listing(&m, 5)?;
    let parent = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let tmp = tempfile::tempdir_in(parent)?;
    put(
        tmp.path(),
        "analysis.json",
        json!({"schema_version":3,"cli":VERSION,"policy":POLICY,"digest":key,"model":m}),
    )?;
    put(
        tmp.path(),
        "local.json",
        json!({"schema_version":1,"root":root}),
    )?;
    write(
        tmp.path(),
        "report.md",
        format!("# Crossmatching\n\n```json\n{result:#}\n```\n"),
    )?;
    publish(tmp.path(), out)?;
    let _ = tmp.keep();
    Ok(result)
}
fn load(dir: &Path) -> Result<Model> {
    ensure!(!dir.is_symlink(), "unsafe analysis");
    let p = safe(dir, "analysis.json")?;
    ensure!(
        p.is_file() && p.metadata()?.len() <= 32 * 1024 * 1024,
        "missing or oversized analysis"
    );
    let v: Value = serde_json::from_reader(fs::File::open(p)?)?;
    ensure!(
        v["schema_version"] == 3,
        "incompatible analysis, rescan with this CLI"
    );
    let m: Model = serde_json::from_value(v["model"].clone())?;
    ensure!(
        m.scope.is_some() && digest(&m)? == v["digest"] && m.parser == v["policy"],
        "corrupt analysis"
    );
    ensure!(
        m.groups
            .iter()
            .flatten()
            .all(|id| m.symbols.contains_key(id))
            && m.symbols.len() <= 3000,
        "invalid group membership"
    );
    ensure!(
        m.symbols.values().all(|s| m.files.contains_key(&s.path)),
        "missing source reference"
    );
    Ok(m)
}
pub fn human(data: &Value) -> Option<String> {
    let rows = data["candidates"].as_array()?;
    let mut lines = vec![format!(
        "{} | {} files, {} symbols, {} gaps",
        data["objective"]["goal"].as_str()?,
        data["files"],
        data["symbols"],
        data["coverage_gaps"].as_array()?.len()
    )];
    for row in rows {
        lines.push(format!(
            "{}  {}  {}  {}  {}",
            row["id"].as_str()?,
            row["location"].as_str()?,
            row["decision"].as_str()?,
            row["effects"],
            row["reason"].as_str()?
        ));
    }
    if !data["objective"]["dependency"].is_null() {
        lines.push(format!(
            "Dependency {} · removal unproven",
            data["objective"]["dependency"]
        ));
    }
    if !data["objective"]["operation"].is_null() {
        lines.push(format!("Operation {}", data["objective"]["operation"]));
    }
    lines.push(data["next"].as_str()?.to_string());
    Some(lines.join("\n"))
}
pub fn dispatch(cmd: Command) -> Result<Value> {
    match cmd {
        Command::Analyze {
            source,
            output,
            scope,
            annotations,
            run,
        } => analyze(&source, &output, scope, annotations, run),
        Command::Candidates { analysis, limit } => views::listing(&load(&analysis)?, limit),
        Command::Explain { analysis, id } => views::explain(&load(&analysis)?, &id),
        Command::Graph {
            analysis,
            focus,
            format,
        } => views::graph_view(&load(&analysis)?, &focus, format == "dot"),
        Command::Plan {
            analysis,
            candidate,
            output,
        } => views::plan(&analysis, &candidate, &output),
        Command::Impact { before, after } if before.join("artifacts/selection.json").exists() => {
            let a = get(&before, "artifacts/selection.json")?;
            let b = get(&after, "artifacts/selection.json")?;
            Ok(
                json!({"objective":b["facts"]["objective"],"before":a["candidate"],"after":b["candidate"],
              "changed_snapshot":a["analysis"]!=b["analysis"],"changed_plan":a["facts"]!=b["facts"],
              "decisions":[a["facts"]["decision"].clone(),b["facts"]["decision"].clone()],
              "execution":"not compared"}),
            )
        }
        Command::Impact { before, after } => views::impact(&load(&before)?, &load(&after)?),
    }
}
pub fn worked(root: &Path, out: &Path) -> Result<()> {
    selected(root, out, "rules::dispatch")
}
pub fn selected(root: &Path, out: &Path, id: &str) -> Result<()> {
    let d = tempfile::tempdir()?;
    let p = d.path().join("analysis");
    let scope = Scope {
        goal: "pilot".into(),
        dependency: None,
        operation: None,
        component: None,
        configuration: "default".into(),
        max_files: 512,
        max_bytes: 4194304,
        max_edges: 8192,
        max_depth: 24,
        explore: false,
    };
    analyze(root, &p, scope, None, vec![])?;
    views::plan(&p, id, out)?;
    Ok(())
}
pub fn current(dir: &Path, root: &Path) -> Result<bool> {
    let record = get(dir, "artifacts/analysis-scope.json")?;
    let scope: Scope = serde_json::from_value(record["scope"].clone())?;
    let now = scan(root, scope)?;
    Ok(record["files"] == digest(&now.files)? && record["excluded"] == digest(&now.excluded)?)
}

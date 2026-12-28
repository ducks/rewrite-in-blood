use super::*;
pub(super) fn known(name: &str) -> Option<&'static str> {
    Some(match name {
        "time::time" | "time::Now" | "time::monotonic" => "clock",
        "os::ReadFile" | "os::Open" | "builtins::open" => "filesystem",
        "os::WriteFile" | "sqlite3::connect" => "persistence",
        "random::random" | "math/rand::Int" | "secrets::token_bytes" => "randomness",
        "os::getenv" | "os::Getenv" => "environment",
        "subprocess::run" | "os/exec::Command" | "os::system" => "process",
        "net/http::Get" | "requests::get" | "socket::socket" => "network",
        "ctypes::CDLL" => "foreign call",

        "std::time::SystemTime::now" | "std::time::Instant::now" => "clock",
        "std::env::var" | "std::env::args" => "environment",
        "std::process::Command::new" | "std::process::exit" => "process",
        "std::thread::spawn" => "concurrency",
        "std::net::TcpStream::connect" => "network",
        "std::io::stdin" | "std::io::read_to_string" => "stdin",
        "std::fs::read_to_string" | "std::fs::read" | "std::fs::File::open" => "filesystem",
        "std::fs::write" => "persistence",
        _ => return None,
    })
}
pub(super) fn resolve(m: &mut Model) {
    let modules = m
        .manifests
        .iter()
        .filter_map(|(path, v)| {
            v["module"]
                .as_str()
                .map(|name| (name, path.trim_end_matches("go.mod").trim_end_matches('/')))
        })
        .collect::<Vec<_>>();
    let ids = m
        .symbols
        .iter()
        .map(|(id, s)| (id.clone(), (s.kind.clone(), s.lang.clone())))
        .collect::<Map<_, _>>();
    for s in m.symbols.values_mut() {
        for e in &mut s.refs {
            if e.certainty != "pending" {
                e.effect = match e.kind.as_str() {
                    "concurrency" => Some("concurrency".into()),
                    "mutation" => Some(e.name.clone()),
                    "unsafe" => Some("possible foreign call".into()),
                    _ => None,
                };
                continue;
            }
            let name = &e.name;
            let head = name.split("::").next().unwrap_or("");
            let alias = m.imports.get(&s.path).and_then(|a| a.get(head));
            let expanded =
                alias.map_or_else(|| name.clone(), |p| format!("{p}{}", &name[head.len()..]));
            let mut local =
                if s.module.is_empty() || alias.is_some() || expanded.starts_with("crate::") {
                    expanded.trim_start_matches("crate::").into()
                } else {
                    format!("{}::{}", s.module, expanded.trim_start_matches("self::"))
                };
            if s.lang == "go" && alias.is_some() {
                for (name, dir) in &modules {
                    if let Some(rest) = expanded.strip_prefix(&format!("{name}/")) {
                        local = format!("{dir}/{rest}")
                            .trim_start_matches('/')
                            .replace('/', "::");
                    }
                }
            }
            if s.lang == "rust"
                && let Some(rest) = expanded.strip_prefix("super::")
                && !s.module.is_empty()
            {
                local = if let Some((parent, _)) = s.module.rsplit_once("::") {
                    format!("{parent}::{rest}")
                } else {
                    rest.into()
                };
            }
            e.target = local;
            e.certainty = "exact".into();
            e.reason = if alias.is_some() {
                "explicit import"
            } else {
                "module scope"
            }
            .into();
            if let Some((k, lang)) = ids.get(&e.target) {
                if k == "ambiguous"
                    || lang != &s.lang
                    || (e.kind == "call" && k != "function")
                    || (e.kind == "type" && k != "type")
                {
                    e.certainty = "possible".into();
                    e.reason = "ambiguous declaration, language or kind".into()
                }
                continue;
            }
            if s.lang == "rust"
                && e.kind == "type"
                && matches!(
                    expanded.as_str(),
                    "String" | "Result" | "Option" | "Vec" | "Self" | "Box"
                )
            {
                e.target = format!("prelude::{expanded}");
                continue;
            }
            if e.kind == "call"
                && (alias.is_some() || s.lang == "rust" && expanded.starts_with("std::"))
                && let Some(effect) = known(&expanded)
            {
                e.target = expanded;
                e.effect = Some(effect.into());
                e.reason = "catalog operation".into();
                continue;
            }
            if alias.is_some() && e.kind == "call" {
                e.effect = Some("unclassified external behavior".into());
            }
            e.target = expanded;
            e.certainty = "unresolved".into();
            e.reason = "no justified local binding or known operation".into();
        }
    }
    let mut forward = Map::<String, Vec<String>>::new();
    let mut reverse = Map::<String, Vec<String>>::new();
    for (id, s) in &m.symbols {
        for e in &s.refs {
            if e.kind == "call" && e.certainty == "exact" && ids.contains_key(&e.target) {
                forward
                    .entry(id.clone())
                    .or_default()
                    .push(e.target.clone());
                reverse
                    .entry(e.target.clone())
                    .or_default()
                    .push(id.clone());
            }
        }
    }
    // Iterative Kosaraju, to bound stack use on long call chains.
    let mut seen = Set::new();
    let mut order = vec![];
    for id in ids.keys() {
        let mut stack = vec![(id, false)];
        while let Some((v, done)) = stack.pop() {
            if done {
                order.push(v);
                continue;
            }
            if seen.insert(v) {
                stack.push((v, true));
                stack.extend(forward.get(v).into_iter().flatten().map(|w| (w, false)));
            }
        }
    }
    seen.clear();
    for id in order.into_iter().rev() {
        let mut stack = vec![id];
        let mut group = vec![];
        while let Some(v) = stack.pop() {
            if seen.insert(v) {
                group.push(v.clone());
                stack.extend(reverse.get(v).into_iter().flatten());
            }
        }
        group.sort();
        if !group.is_empty() {
            m.groups.push(group)
        }
    }
    m.groups.reverse();
}
#[derive(Default)]
pub(super) struct Slice {
    pub moved: Set<String>,
    pub keep: Set<String>,
    pub tests: Set<String>,
    pub unknown: Set<String>,
    pub effects: Map<String, Vec<String>>,
    pub direct: Set<String>,
    pub refs: Vec<(String, Edge)>,
}
pub(super) fn slice(m: &Model, roots: &[String]) -> Slice {
    let mut r = Slice::default();
    let mut queue = VecDeque::new();
    for id in roots {
        if r.moved.insert(id.clone()) {
            queue.push_back((id.clone(), vec![id.clone()]));
        }
    }
    while let Some((id, path)) = queue.pop_front() {
        let s = &m.symbols[&id];
        for e in &s.refs {
            r.refs.push((id.clone(), e.clone()));
            let at = format!("{}:{} {}", s.path, e.line, e.name);
            if let Some(effect) = &e.effect {
                if path.len() == 1 {
                    r.direct.insert(effect.clone());
                }
                r.effects.entry(effect.clone()).or_insert_with(|| {
                    let mut p = path.clone();
                    p.push(at.clone());
                    p
                });
            }
            if e.certainty != "exact" {
                r.unknown.insert(format!("{at} ({})", e.reason));
            } else if m.symbols.contains_key(&e.target) && !r.moved.contains(&e.target) {
                if path.len() > m.objective().max_depth || r.moved.len() >= 256 {
                    r.unknown.insert("closure limit".into());
                    continue;
                }
                let mut next = path.clone();
                next.push(e.target.clone());
                r.moved.insert(e.target.clone());
                queue.push_back((e.target.clone(), next));
            }
        }
    }
    for (id, s) in &m.symbols {
        if !r.moved.contains(id)
            && s.refs
                .iter()
                .any(|e| e.kind == "call" && e.certainty == "exact" && r.moved.contains(&e.target))
        {
            if s.test {
                r.tests.insert(id.clone());
            } else {
                r.keep.insert(id.clone());
            }
        }
    }
    r
}

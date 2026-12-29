//! Local skill discovery without global configuration or copies of the workflow.
use super::*;

#[derive(Clone, clap::ValueEnum)]
pub enum Agent {
    Codex,
    Claude,
    Claux,
    All,
}

pub fn install(w: &Path, agent: Agent) -> Result<Value> {
    check(w)?;
    let mut files = Vec::new();
    if matches!(agent, Agent::All | Agent::Claux | Agent::Claude) {
        files.push((
            "CLAUDE.md".to_string(),
            content("templates/entry.md")?.to_owned(),
        ));
    }
    if matches!(agent, Agent::All | Agent::Codex) {
        files.push((
            "AGENTS.md".to_string(),
            content("templates/entry.md")?.to_owned(),
        ));
    }
    for (enabled, base) in [
        (matches!(agent, Agent::All | Agent::Codex), ".agents"),
        (matches!(agent, Agent::All | Agent::Claude), ".claude"),
    ] {
        if !enabled {
            continue;
        }
        for item in catalog()?.skills {
            let name = item.name;
            let path = skill(&name);
            if !safe(w, &path)?.exists() {
                continue;
            }
            let (front, _) = content(&path)?
                .split_once("\n---\n")
                .context("skill header")?;
            let body = format!(
                "{front}\n---\n\nRead migration.json and [the canonical skill](../../../{path}) in the migration workspace. Follow its requirements in skills.json. Keep source immutable.\n"
            );
            files.push((format!("{base}/skills/{name}/SKILL.md"), body));
        }
    }
    let mut new = Vec::new();
    for (p, body) in &files {
        let dest = safe(w, p)?;
        if dest.exists() {
            ensure!(
                read(w, p)? == body.as_bytes(),
                "existing custom instructions at {p}, refusing to overwrite"
            );
        } else {
            new.push((dest, body));
        }
    }
    for (dest, body) in &new {
        fs::create_dir_all(dest.parent().context("install parent")?)?;
        fs::File::create_new(dest)?.write_all(body.as_bytes())?;
    }
    Ok(
        json!({"created":new.len(),"paths":files.iter().map(|(p,_)|p).collect::<Vec<_>>(),"scope":"workspace only"}),
    )
}

use super::*;
use std::collections::{BTreeMap, BTreeSet};
pub static ASSETS: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/assets.rs"));
pub const ROOT: &str = "rewrite-in-blood";
pub fn asset(p: &str) -> Result<&'static [u8]> {
    ASSETS
        .iter()
        .find(|a| a.0 == p)
        .map(|a| a.1)
        .with_context(|| format!("missing asset {p}"))
}
pub fn content(p: &str) -> Result<&'static str> {
    Ok(std::str::from_utf8(asset(p)?)?)
}
pub fn revision() -> String {
    hash(json!(ASSETS.iter().map(|(p, b)| (p, hash(b))).collect::<Vec<_>>()).to_string())
}
#[derive(Deserialize, Serialize)]
pub struct Pin {
    pub repository: String,
    pub revision: String,
    pub compiler: String,
    license: String,
    pub files: BTreeMap<String, String>,
}
pub fn pin() -> Result<Pin> {
    Ok(toml::from_str(content("upstream/blood.lock.toml")?)?)
}
/// Capture policy is separate from the hashed workspace assets. Keep the
/// observed label in evidence, including when the raw release is used.
pub fn capture_compiler(version: &str) -> Result<bool> {
    let packaged = pin()?.compiler;
    let releases: BTreeMap<String, String> = toml::from_str(include_str!("compiler-images.toml"))?;
    Ok(version == packaged || releases.get(&packaged).is_some_and(|raw| raw == version))
}

pub fn upstream(dir: Option<&Path>) -> Result<()> {
    let p = pin()?;
    ensure!(
        p.revision.len() == 40
            && p.revision.bytes().all(|b| b.is_ascii_hexdigit())
            && p.repository == "https://github.com/anomalyco/blood"
            && p.license == "MIT"
            && p.compiler.starts_with("blood ")
            && p.files.len() == 6,
        "invalid pin"
    );
    for (path, h) in p.files {
        let actual = match dir {
            Some(d) => hash(read(d, &path)?),
            None => hash(asset(&format!("upstream/anomaly/{path}"))?),
        };
        ensure!(
            actual == h,
            "upstream hash mismatch for {path}, expected {h}"
        );
    }
    Ok(())
}
#[derive(Deserialize, Serialize)]
pub struct Skill {
    pub name: String,
    description: String,
    kind: String,
    requires: Vec<String>,
}
#[derive(Deserialize, Serialize)]
pub struct Catalog {
    schema_version: u32,
    pub skills: Vec<Skill>,
    pub guides: Vec<String>,
}
pub fn catalog() -> Result<Catalog> {
    Ok(serde_json::from_slice(asset("skills.json")?)?)
}
pub fn skill(n: &str) -> String {
    format!("skills/{n}/SKILL.md")
}
pub fn guide(n: &str) -> Result<String> {
    ensure!(
        catalog()?.guides.iter().any(|g| g == n),
        "unsupported language {n}, choose rust, python or go"
    );
    Ok(format!("guides/{n}.md"))
}
impl Catalog {
    fn visit(&self, n: &str, stack: &mut BTreeSet<String>, paths: &mut Vec<String>) -> Result<()> {
        let s = self
            .skills
            .iter()
            .find(|s| s.name == n)
            .with_context(|| format!("unknown skill {n}"))?;
        if paths.contains(&skill(n)) {
            return Ok(());
        }
        ensure!(stack.insert(n.into()), "cycle at {n}");
        for dep in &s.requires {
            self.visit(dep, stack, paths)?
        }
        stack.remove(n);
        paths.push(skill(n));
        Ok(())
    }
    pub fn context(&self, n: &str, with: &[String]) -> Result<Vec<String>> {
        let mut paths = vec![];
        for name in std::iter::once(n).chain(with.iter().map(String::as_str)) {
            self.visit(name, &mut BTreeSet::new(), &mut paths)?
        }
        Ok(paths)
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.schema_version == 1
                && self.skills.len() == 21
                && self.guides == ["python", "rust", "go"],
            "catalog schema"
        );
        let mut seen = BTreeSet::new();
        for s in &self.skills {
            let n = &s.name;
            ensure!(
                seen.insert(n)
                    && (n == ROOT || n.starts_with("rib-"))
                    && n.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'),
                "duplicate or invalid ID {n}"
            );
            ensure!(
                (n == ROOT) == s.requires.is_empty()
                    && self.context(n, &[])?.first() == Some(&skill(ROOT)),
                "unreachable {n}"
            );
            let body = content(&skill(n))?;
            ensure!(
                !s.description.is_empty()
                    && body.starts_with(&format!(
                        "---\nname: {n}\ndescription: {}\n---\n",
                        s.description
                    )),
                "frontmatter {n}"
            );
            links(&skill(n), body)?;
        }
        for g in &self.guides {
            let path = guide(g)?;
            links(&path, content(&path)?)?
        }
        for (_, path) in TEMPLATES {
            asset(path)?;
        }
        ensure!(
            ASSETS.windows(2).all(|w| w[0].0 < w[1].0),
            "duplicate or unsorted assets"
        );
        for (p, b) in ASSETS {
            if p.starts_with("schemas/") {
                let schema: Value = serde_json::from_slice(b)?;
                ensure!(
                    schema["properties"]["schema_version"]["const"] == 1,
                    "schema {p}"
                );
            }
            if p.starts_with("skills/") {
                ensure!(
                    seen.iter().any(|n| skill(n) == *p),
                    "unexpected skill file {p}"
                );
            }
        }
        for schema in ["migration", "evidence", "contracts", "envelope"] {
            asset(&format!("schemas/{schema}.json"))?;
        }
        for name in examples::NAMES {
            let prefix = format!("solutions/{name}");
            for f in [
                "contract.md",
                "review.json",
                "blood/main.blood",
                "blood/package.blood",
            ] {
                asset(&format!("{prefix}/{f}"))?;
            }
            let c = evidence::parse_contract(serde_json::from_slice(asset(&format!(
                "{prefix}/contracts.json"
            ))?)?)?;
            ensure!(c.slice == name, "slice identity");
            for case in c.cases {
                asset(&format!("{prefix}/fixtures/{}", case.id))?;
            }
            let review: Value = serde_json::from_slice(asset(&format!("{prefix}/review.json"))?)?;
            for file in review["files"].as_array().context("example files")? {
                asset(&format!(
                    "examples/{name}/{}",
                    file.as_str().context("source filename")?
                ))?;
            }
        }
        upstream(None)
    }
}
fn links(path: &str, body: &str) -> Result<()> {
    for link in body.split("](").skip(1) {
        let link = link.split_once(')').context("unclosed link")?.0;
        let mut p = PathBuf::from(path);
        p.pop();
        for part in link.split('/') {
            if part == ".." {
                ensure!(p.pop(), "escaping link")
            } else {
                p.push(part)
            }
        }
        asset(p.to_str().unwrap())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn graph_mutations() -> Result<()> {
        let mut c = catalog()?;
        c.validate()?;
        c.skills[2].name = c.skills[1].name.clone();
        assert!(c.validate().unwrap_err().to_string().contains("duplicate"));
        let mut c = catalog()?;
        c.skills[1].requires = vec![c.skills[2].name.clone()];
        assert!(c.validate().unwrap_err().to_string().contains("cycle"));
        assert!(c.context("rib-fake", &[]).is_err());
        assert!(links("guides/go.md", "[bad](missing.md)").is_err());
        assert!(asset("absent").is_err());
        let c = catalog()?;
        let paths = c.context("rib-port", &["rib-services".into(), "rib-services".into()])?;
        assert_eq!(paths.len(), 8);
        assert_eq!(paths.iter().collect::<BTreeSet<_>>().len(), paths.len());
        assert!(!paths.contains(&skill("rib-verify")));
        assert_eq!(paths[0], skill(ROOT));
        Ok(())
    }
    #[test]
    fn pin_corruption() -> Result<()> {
        let d = tempfile::tempdir()?;
        for file in pin()?.files.keys() {
            write(d.path(), file, asset(&format!("upstream/anomaly/{file}"))?)?
        }
        upstream(Some(d.path()))?;
        write(d.path(), "LICENSE", "edited")?;
        assert!(
            upstream(Some(d.path()))
                .unwrap_err()
                .to_string()
                .contains("hash mismatch")
        );
        Ok(())
    }
}

use super::*;
use std::{
    io::{Read, Seek},
    os::unix::process::CommandExt,
    process::Command,
    time::{Duration, Instant},
};
#[derive(Debug)]
pub struct Output {
    pub state: String,
    pub code: Option<i32>,
    pub out: Vec<u8>,
    pub err: Vec<u8>,
}
impl Output {
    pub fn success(&self) -> Result<String> {
        ensure!(
            self.state == "exit" && self.code == Some(0),
            "blocked: {} {:?} {} {}",
            self.state,
            self.code,
            String::from_utf8_lossy(&self.err),
            String::from_utf8_lossy(&self.out)
        );
        Ok(String::from_utf8_lossy(&self.out).trim().into())
    }
}
pub fn tool(name: &str) -> Result<PathBuf> {
    for p in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        if !p.is_absolute() {
            continue;
        }
        let t = p.join(name);
        let Ok(c) = t.canonicalize() else { continue };
        if c.starts_with("/usr/bin")
            || c.starts_with("/usr/lib/go/bin")
            || c.starts_with("/nix/store")
            || c.starts_with("/usr/local/bin")
            || std::env::var_os("HOME").is_some_and(|h| {
                c.starts_with(Path::new(&h).join(".rustup/toolchains"))
                    || c.starts_with(Path::new(&h).join(".cargo/bin"))
            })
        {
            return Ok(t);
        }
    }
    bail!("blocked: missing trusted {name}")
}
pub fn execute(
    dir: &Path,
    exe: &Path,
    args: &[&str],
    input: &[u8],
    seconds: u64,
) -> Result<Output> {
    supervise(dir, exe, args, input, Duration::from_secs(seconds), None)
}

pub fn request(exe: &Path, input: &[u8]) -> Result<Output> {
    let d = tempfile::tempdir()?;
    supervise(
        d.path(),
        exe,
        &[],
        input,
        Duration::from_millis(500),
        Some(256),
    )
}

pub fn batch(exe: &Path, input: &[u8]) -> Result<Output> {
    let d = tempfile::tempdir()?;
    supervise(
        d.path(),
        exe,
        &[],
        input,
        Duration::from_millis(500),
        Some(65536),
    )
}

fn supervise(
    dir: &Path,
    exe: &Path,
    args: &[&str],
    input: &[u8],
    limit: Duration,
    stdout_limit: Option<usize>,
) -> Result<Output> {
    let mut stdin = tempfile::tempfile()?;
    stdin.write_all(input)?;
    stdin.rewind()?;
    let mut out = tempfile::tempfile()?;
    let mut err = tempfile::tempfile()?;
    let cache = tempfile::tempdir()?;
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .current_dir(dir)
        .env_clear()
        .env("HOME", dir)
        .env(
            "PATH",
            format!(
                "{}:/usr/bin:/bin",
                tool("cc")
                    .unwrap_or_default()
                    .parent()
                    .unwrap_or(Path::new("/usr/bin"))
                    .display()
            ),
        )
        .env("GOCACHE", dir.join("go-cache"))
        .env("GOPROXY", "off")
        .env("GOTOOLCHAIN", "local")
        .env("GOENV", "off")
        .env("BLOOD_CACHE_DIR", cache.path())
        .env("BLOOD_TOOLCHAIN", "local")
        .env("BLOOD_TOOLCHAIN_AUTO", "0")
        .env("BLOOD_OFFLINE", "1")
        .env("BLOOD_CALLS", "off")
        .env("LC_ALL", "C")
        .stdin(stdin)
        .stdout(out.try_clone()?)
        .stderr(err.try_clone()?)
        .process_group(0);
    if let Ok(h) = std::env::var("HOME") {
        cmd.env("RUSTUP_HOME", Path::new(&h).join(".rustup"))
            .env("RUSTUP_AUTO_INSTALL", "0");
    }
    if stdout_limit.is_some() {
        cmd.env_clear().env("LC_ALL", "C");
    }
    let start = Instant::now();
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return Ok(Output {
                state: "failed-to-launch".into(),
                code: None,
                out: vec![],
                err: e.to_string().into_bytes(),
            });
        }
    };
    let group = child.id() as i32;
    let (mut state, code) = loop {
        if start.elapsed() > limit {
            break ("timeout", None);
        }
        if let Some(status) = child.try_wait()? {
            break (
                if status.code().is_some() {
                    "exit"
                } else {
                    "signaled"
                },
                status.code(),
            );
        }

        if out.metadata()?.len() > 65536 || err.metadata()?.len() > 65536 {
            break ("truncated", None);
        }
        std::thread::sleep(Duration::from_micros(if stdout_limit.is_some() {
            250
        } else {
            5000
        }))
    };
    // Each process starts its own group, including ordinary tool descendants.
    unsafe {
        libc::kill(-group, libc::SIGKILL);
    }
    child.wait()?;
    let mut bytes = |file: &mut fs::File| -> Result<Vec<u8>> {
        file.rewind()?;
        let mut b = vec![];
        file.take(65537).read_to_end(&mut b)?;
        if b.len() > 65536 {
            state = "truncated";
            b.truncate(65536)
        }
        Ok(b)
    };
    let out = bytes(&mut out)?;
    let err = bytes(&mut err)?;
    if stdout_limit.is_some_and(|n| out.len() > n || err.len() > 4096) {
        state = "truncated";
    }
    Ok(Output {
        state: state.into(),
        code,
        out,
        err,
    })
}
pub fn probe(name: &str) -> Result<String> {
    let d = tempfile::tempdir()?;
    let args: &[&str] = match name {
        "go" => &["version"],
        "blood" => &["-V"],
        "arf" => &["--help"],
        _ => &["--version"],
    };
    let s = execute(d.path(), &tool(name)?, args, &[], 5)?.success()?;
    Ok(if name == "arf" {
        if s.contains("check ") {
            "check available"
        } else {
            "legacy without check"
        }
        .into()
    } else {
        s.lines().next().unwrap_or("").to_owned()
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failures_are_distinct() -> Result<()> {
        let d = tempfile::tempdir()?;
        let run =
            |exe: &str, args: &[&str], limit| execute(d.path(), Path::new(exe), args, &[], limit);
        assert_eq!(run("missing", &[], 1)?.state, "failed-to-launch");
        if Path::new("/usr/bin/sleep").exists() {
            assert_eq!(run("/usr/bin/sleep", &["2"], 0)?.state, "timeout");
            assert_eq!(
                run("/usr/bin/head", &["-c", "70000", "/dev/zero"], 1)?.state,
                "truncated"
            );
        }
        Ok(())
    }
}

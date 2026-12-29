use super::*;
use std::os::unix::fs::PermissionsExt;

fn fixture(d: &Path, body: &str) -> Result<Binding> {
    let path = d.join("child");
    fs::write(&path, format!("#!/bin/sh\n{body}\n"))?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
    Ok(Binding {
        sha: digest(&path)?,
        path,
    })
}
#[test]
fn response_requires_exact_bytes() {
    let good = response(0, "late");
    for bad in [
        response(1, "late"),
        response(0, "other"),
        good.replace(":1", ":2"),
        good.replace(":0", ":true"),
        good.replace(":0", ":0,\"id\":0"),
        good.clone() + "\n",
        good.clone() + "debug",
        good[..10].into(),
    ] {
        assert!(
            decode(
                0,
                &Output {
                    state: "exit".into(),
                    code: Some(0),
                    out: bad.into_bytes(),
                    err: vec![]
                }
            )
            .is_err()
        )
    }
}
#[test]
fn shadow_failures_never_override() -> Result<()> {
    let d = tempfile::tempdir()?;
    let valid = format!("printf '%s' '{}'", response(0, "on-time"));
    for (body, reason) in [
        ("kill -KILL $$", "signaled"),
        ("while :; do :; done", "timeout"),
        ("printf '{'", "invalid-response"),
        (&format!("{valid}; exit 2"), "nonzero"),
        (&format!("{valid}; printf x"), "invalid-response"),
        (
            "i=0; while [ $i -lt 500 ]; do printf '0123456789' >&2; i=$((i+1)); done",
            "truncated",
        ),
        (
            "i=0; while [ $i -lt 50 ]; do printf '0123456789'; i=$((i+1)); done",
            "truncated",
        ),
    ] {
        let pilot = Pilot {
            mode: Mode::Shadow,
            binding: Some(fixture(d.path(), body)?),
            fallback: false,
        };
        let r = run(&pilot, &cases()?[..1])?;
        assert_eq!(r["trace"][0]["reason"], reason);
        assert_eq!(r["counts"]["agreement"], 0);
        assert_eq!(r["counts"]["original_calls"], 1);
        assert_eq!(r["visible"]["effects"], json!([[0, "A", 0, 0]]));
    }
    Ok(())
}
#[test]
fn descendants_and_early_close() -> Result<()> {
    let d = tempfile::tempdir()?;
    let b = fixture(
        d.path(),
        &format!(
            "exec 0<&-; (while :; do :; done) & echo $! >&2; printf '%s' '{}'",
            response(0, "stale")
        ),
    )?;
    let o = b.call(&[0; 256])?;
    assert_eq!(decode(0, &o)?, "stale");
    #[cfg(target_os = "linux")]
    {
        let pid = std::str::from_utf8(&o.err)?.trim().parse::<u32>()?;
        for _ in 0..100 {
            if fs::read_to_string(format!("/proc/{pid}/stat")).map_or(true, |s| s.contains(") Z "))
            {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("descendant survived")
    }
    #[cfg(not(target_os = "linux"))]
    Ok(())
}
#[test]
fn single_commit_and_safe_recompute() -> Result<()> {
    let d = tempfile::tempdir()?;
    let q = cases()?;
    let mut p = Pilot {
        mode: Mode::Candidate,
        binding: Some(fixture(d.path(), "exit 8")?),
        fallback: true,
    };
    let r = run(&p, &q)?;
    assert_eq!(r["counts"]["fallbacks"], 7);
    assert_eq!(r["counts"]["original_calls"], 7);
    assert_eq!(
        r["visible"]["effects"],
        json!([[0, "A", 0, 0], [5, "C", 1, 0], [6, "D", 999999, 999999]])
    );
    fixture(d.path(), "exit 0")?;
    let r = run(&p, &q)?;
    assert_eq!(r["closed"], true);
    assert_eq!(r["counts"]["launch_attempts"], 0);
    p.binding = Some(fixture(
        d.path(),
        &format!("printf '%s' '{}'", response(0, "stale")),
    )?);
    let r = run(&p, &q[2..3])?;
    assert_eq!(r["counts"]["original_calls"], 0);
    assert_eq!(r["visible"]["effects"], json!([]));
    Ok(())
}
#[test]
fn swapped_timestamps_fail_contract() -> Result<()> {
    let q = cases()?;
    let [a, b, d, t] = q[3].2;
    assert_ne!(original([a, b, t, d]), q[3].3);
    assert_eq!(verdict(true, false, false), "contract_conflict");
    Ok(())
}

#[test]
fn original_cli_conformance() -> Result<()> {
    let contract = evidence::parse_contract(serde_json::from_slice(asset(
        "solutions/rust-lease/contracts.json",
    )?)?)?;
    for case in contract.cases {
        let data = asset(&format!("solutions/rust-lease/fixtures/{}", case.id))?;
        assert_eq!(snapshot(data).map(lease::decide), lease::parse(data));
    }
    Ok(())
}

/// Opt-in, real Rust caller. Use only the explicit, reviewed pilot paths.
#[test]
#[ignore = "requires two local Blood builds"]
fn autotransfusion() -> Result<()> {
    let bind = |key| -> Result<Binding> {
        let path = clean(Path::new(&std::env::var(key)?))?;
        Ok(Binding {
            sha: digest(&path)?,
            path,
        })
    };
    let good = bind("AUTO_GOOD")?;
    let bad = bind("AUTO_BAD")?;
    let expected = [
        "both_violate",
        "possible_correction",
        "candidate_regression",
        "unresolved",
        "contract_conflict",
        "unresolved",
        "unresolved",
        "supported",
    ];
    let round = |mode: Mode, artifact: &Binding| -> Result<Value> {
        let mut rows = vec![];
        let mut accepted = vec![];
        let (mut calls, mut launches) = (0, 0);
        for (i, want) in expected.iter().enumerate() {
            let bits = format!("{i:03b}");
            let rust = (mode != Mode::Candidate).then(|| {
                calls += 1;
                verdict(i & 4 != 0, i & 2 != 0, i & 1 != 0)
            });
            let blood = if mode == Mode::Original {
                None
            } else {
                launches += 1;
                let o = artifact.call(bits.as_bytes())?;
                ensure!(
                    o.state == "exit" && o.code == Some(0) && o.err.is_empty(),
                    "pilot failed"
                );
                Some(String::from_utf8(o.out)?)
            };
            let answer = rust.or(blood.as_deref()).context("missing decision")?;
            ensure!(answer == *want, "incorrect effective decision");
            if answer == "supported" {
                accepted.push(bits.clone());
            }
            rows.push(
                json!({"case":bits,"rust":rust,"blood":blood,"effective":answer,"expected":want}),
            );
        }
        ensure!(accepted == ["111"], "incorrect effects");
        Ok(json!({"mode":mode,"direct":calls,"launches":launches,"rows":rows,"accepted":accepted}))
    };
    let original = round(Mode::Original, &bad)?;
    let shadow = round(Mode::Shadow, &bad)?;
    let verified = |report: &Value| {
        report["rows"]
            .as_array()
            .is_some_and(|rows| rows.len() == 8 && rows.iter().all(|r| r["blood"] == r["expected"]))
    };
    ensure!(
        !verified(&shadow) && shadow["rows"][4]["blood"] == "supported",
        "missing negative"
    );
    let repaired = round(Mode::Shadow, &good)?;
    ensure!(verified(&repaired), "selection blocked");
    let candidate = round(Mode::Candidate, &good)?;
    let rollback = round(Mode::Original, &bad)?;
    ensure!(candidate["direct"] == 0 && rollback == original, "routing");
    let out = PathBuf::from(std::env::var("AUTO_REPORT")?);
    let mut f = fs::File::create_new(out)?;
    serde_json::to_writer_pretty(
        &mut f,
        &json!({"schema_version":1,"host":host()?,"broken":bad.sha,"verified":good.sha,"original":original,"shadow":shadow,"repaired":repaired,"candidate":candidate,"rollback":rollback}),
    )?;
    Ok(())
}

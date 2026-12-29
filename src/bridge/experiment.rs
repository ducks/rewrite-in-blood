use super::*;

/// The self-scan marked this helper "investigate" for partial coverage.
/// Exercise only the pure truth table, never the surrounding evidence I/O.
pub(super) fn experiment() -> Result<Value> {
    let d = tempfile::tempdir()?;
    copy("solutions/bridge/verdict/", d.path())?;
    let blood = tool("blood")?;
    let identity = compiler(d.path(), &blood)?;
    ensure!(
        identity["version"] == pin()?.compiler,
        "blocked: compiler pin"
    );
    build(d.path(), &blood, &["build", "-o", "app"])?;
    let path = d.path().join("app");
    let b = Binding {
        sha: digest(&path)?,
        path,
    };
    let mut rows = vec![];
    let mut accepted = vec![];
    for (i, expected) in [
        "both_violate",
        "possible_correction",
        "candidate_regression",
        "unresolved",
        "contract_conflict",
        "unresolved",
        "unresolved",
        "supported",
    ]
    .iter()
    .enumerate()
    {
        let bits = format!("{i:03b}");
        let rust = verdict(i & 4 != 0, i & 2 != 0, i & 1 != 0);
        let o = b.call(bits.as_bytes())?;
        ensure!(
            o.state == "exit"
                && o.code == Some(0)
                && o.err.is_empty()
                && o.out == expected.as_bytes()
                && rust == *expected,
            "mismatch: verdict {bits}"
        );
        if o.out == b"supported" {
            accepted.push(bits.clone())
        }
        rows.push(json!({"bits":bits,"rust":rust,"blood":String::from_utf8(o.out)?}));
    }
    Ok(
        json!({"schema_version":1,"component":"donor::run::verdict","artifact":b.sha,"compiler":identity,"rows":rows,"accepted":accepted,"recommendation":"Keep original. Eight combinations covered, evidence provenance and caller effects remain Rust-owned. No live cutover."}),
    )
}

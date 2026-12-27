use super::*;
use crate::{
    examples::{build, copy},
    process::{execute, tool},
};
use std::time::Instant;

fn output(exe: &Path, input: &str) -> Result<String> {
    let d = tempfile::tempdir()?;
    let o = execute(d.path(), exe, &[], input.as_bytes(), 5)?;
    o.success()?;
    ensure!(o.err.is_empty(), "unexpected stderr");
    Ok(String::from_utf8(o.out)?)
}
struct Pair<'a> {
    source: &'a Path,
    target: &'a Path,
    fifo: bool,
}
impl Pair<'_> {
    // Only retain successful permutations of the same records at a tied priority.
    fn witness(&self, input: &str) -> Result<Value> {
        let a = output(self.source, input)?;
        let b = output(self.target, input)?;
        ensure!(
            a != b && a.ends_with('\n') && b.ends_with('\n'),
            "no order disagreement"
        );
        let sorted = |s: &str| {
            let mut v = s.lines().map(str::to_owned).collect::<Vec<_>>();
            v.sort();
            v
        };
        ensure!(sorted(&a) == sorted(&b), "changed records");
        let rows = input
            .lines()
            .map(|l| l.split_once(' ').context("invalid row"))
            .collect::<Result<Vec<_>>>()?;
        let mut expected = String::new();
        if self.fifo {
            let mut jobs = rows
                .iter()
                .map(|(t, k)| Ok((t.parse::<u32>()?, k)))
                .collect::<Result<Vec<_>>>()?;
            jobs.sort_by_key(|(t, _)| *t);
            for (_, key) in jobs {
                expected.push_str(key);
                expected.push('\n');
            }
        } else {
            let mut items = rows
                .iter()
                .map(|(k, n)| Ok((std::cmp::Reverse(n.parse::<u32>()?), k)))
                .collect::<Result<Vec<_>>>()?;
            items.sort();
            for (std::cmp::Reverse(n), k) in items.into_iter().take(5) {
                if n > 0 {
                    expected += &format!("{k} {n}\n");
                }
            }
        }
        ensure!(a == expected, "source contract conflict");
        let priority = |line: &str| {
            if self.fifo {
                rows.iter()
                    .find(|(_, k)| *k == line)
                    .map(|p| p.0.to_string())
            } else {
                line.split_once(' ').map(|p| p.1.to_owned())
            }
        };
        ensure!(
            a.lines().map(priority).eq(b.lines().map(priority)),
            "different failure class"
        );
        Ok(
            json!({"source":a,"target":b,"delivered":[a.lines().count(),b.lines().count()],"assessment":verdict(a==b,a==expected,b==expected)}),
        )
    }
    fn shrink(&self, w: &Path, input: &str, replay: &Value) -> Result<Value> {
        let start = Instant::now();
        let original = self.witness(input)?;
        let mut attempts = 0;
        const LIMIT: usize = 64;
        let mut accept = |rows: &[String]| {
            if attempts >= LIMIT || rows.len() < 2 {
                return false;
            }
            attempts += 1;
            self.witness(&rows.join("\n")).is_ok()
        };
        let mut rows = input.lines().map(str::to_owned).collect::<Vec<_>>();
        let mut size = rows.len() / 2;
        while size > 0 {
            let mut i = 0;
            while i + size <= rows.len() {
                let mut trial = rows.clone();
                trial.drain(i..i + size);
                if accept(&trial) { rows = trial } else { i += 1 }
            }
            size /= 2;
        }
        // Simplify a tied priority together, then try shorter identifiers.
        let mut trial = rows.clone();
        for line in &mut trial {
            let (a, b) = line.split_once(' ').unwrap();
            *line = if self.fifo {
                format!("0 {b}")
            } else {
                format!("{a} 1")
            };
        }
        if accept(&trial) {
            rows = trial
        }
        for i in 0..rows.len() {
            let mut trial = rows.clone();
            let (a, b) = rows[i].split_once(' ').unwrap();
            trial[i] = if self.fifo {
                format!("{a} {}", &b[..1])
            } else {
                format!("{} {b}", &a[..1])
            };
            if trial[i].len() < rows[i].len() && accept(&trial) {
                rows = trial
            }
        }
        let reduced = rows.join("\n");
        write(w, "reduced.txt", &reduced)?;
        write(w, "original.txt", input)?;
        let first = self.witness(&reduced).ok();
        let stable = first.is_some() && first == self.witness(&reduced).ok();
        let result = json!({
            "schema_version": 2,
            "property": if self.fifo{"SEQUENCE"}else{"ORDER"},
            "side": "target",
            "class": "tie permutation",
            "original": original,
            "original_sha256": hash(input),
            "input": reduced,
            "reduced_sha256": hash(&reduced),
            "observation": first,
            "attempts": attempts,
            "limit": LIMIT,
            "elapsed_ms": start.elapsed().as_millis(),
            "stop": if !stable{"unstable"}else if attempts>=LIMIT{"limit"}else{"reduced"},
            "seed": null,
            "replay": replay,
        });
        put(w, "reduction.json", result.clone())?;
        Ok(result)
    }
}

pub(super) fn top(
    w: &Path,
    source: &Path,
    target: &Path,
    input: &str,
    replay: &Value,
) -> Result<()> {
    Pair {
        source,
        target,
        fifo: false,
    }
    .shrink(w, input, replay)?;
    Ok(())
}
pub(super) fn dispatch_demo(w: &Path) -> Result<Value> {
    fresh(w)?;
    let go = tempfile::tempdir()?;
    let src = go.path();
    copy("examples/go-dispatch/", src)?;
    build(src, &tool("go")?, &["build", "-o", "original", "main.go"])?;
    let source = src.join("original");
    let blood = tool("blood")?;
    let packages = tempfile::tempdir()?;
    let compile = |negative: bool| -> Result<tempfile::TempDir> {
        let d = tempfile::tempdir_in(packages.path())?;
        copy("solutions/go-dispatch/blood/", d.path())?;
        if negative {
            write(
                d.path(),
                "main.blood",
                content("solutions/go-dispatch/blood/main.blood")?
                    .replace("a.seq.cmp(b.seq)", "a.id.cmp(b.id)"),
            )?;
        }
        build(d.path(), &blood, &["build", "-o", "app"])?;
        Ok(d)
    };
    let bad = compile(true)?;
    let target = bad.path().join("app");
    let pair = Pair {
        source: &source,
        target: &target,
        fifo: true,
    };
    let mut demo = pair.shrink(
        w,
        "1 z\n1 a\n2 b",
        &json!(["rewrite-in-blood", "corpus", "dispatch", "--output", "NEW"]),
    )?;
    let input = string(&demo, "input")?;
    let answer = output(&source, input)?;
    let faulty = output(&target, input)?;
    let repaired = output(&compile(false)?.path().join("app"), input)?;
    ensure!(
        answer == repaired && answer == "z\na\n" && faulty != answer,
        "unexpected FIFO result"
    );
    demo["repaired"] = json!(repaired);
    demo["shared_fault_fixture"] = json!({"parity":true,"both":faulty,"assessment":verdict(true,faulty==answer,faulty==answer)});
    demo["rule"] = json!("Equal timestamps dispatch in acceptance order.");
    demo["compiler"] = compiler(bad.path(), &blood)?;
    put(w, "demo.json", demo.clone())?;
    Ok(demo)
}

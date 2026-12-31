use serde_json::{Value, json};
use std::{fs, os::unix::fs::symlink, path::Path, process::Command};
fn cli(d: &Path, args: &[&str], code: i32) -> Value {
    let r = Command::new(env!("CARGO_BIN_EXE_rewrite-in-blood"))
        .current_dir(d)
        .env_clear()
        .env("PATH", "")
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(r.status.code(), Some(code), "{args:?} {r:?}");
    let bytes = if code == 0 {
        assert!(r.stderr.is_empty());
        r.stdout
    } else {
        assert!(r.stdout.is_empty());
        r.stderr
    };
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["schema_version"], 1);
    assert!(v["kind"].is_string());
    assert!(v.get("data").is_some());
    v["data"].clone()
}
fn setup() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    fs::write(d.join("tool"), "outside").unwrap();
    fs::create_dir(d.join("read only")).unwrap();
    fs::write(d.join("read only/main.py"), "open('SENTINEL','w').close()").unwrap();
    tmp
}
const INIT: [&str; 7] = [
    "init",
    "--source",
    "read only",
    "--from",
    "python",
    "--output",
    "out",
];
#[test]
fn offline_safety() {
    let tmp = setup();
    let d = tmp.path();
    let run = |a: &[&str], c| cli(d, a, c);
    run(&["bad"], 2);
    run(&["--json", "context", "unknown"], 2);
    let a = run(&["context", "rib-port", "--with", "rib-services"], 0);
    assert_eq!(
        a,
        run(&["context", "rib-port", "--with", "rib-services"], 0)
    );
    let doc = run(&["doctor"], 0);
    for k in ["blood", "go", "python3", "arf"] {
        assert!(doc[k].as_str().unwrap().contains("missing"))
    }
    for n in ["python-order", "go-dispatch", "rust-lease"] {
        run(&["example", "run", n, "--output", "absent"], 3);
    }
    symlink("read only", d.join("alias")).unwrap();
    symlink("missing", d.join("broken")).unwrap();
    symlink("../tool", d.join("read only/escape")).unwrap();
    for out in ["read only/m", "alias/m", "broken", "alias/../other"] {
        let mut a = INIT;
        a[6] = out;
        run(&a, 5);
    }
    let mut perms = fs::metadata(d.join("read only")).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(d.join("read only"), perms).unwrap();
    run(&INIT, 0);
    run(&INIT, 5);
    run(&["assess", "out", "--file", "escape"], 5);
    run(&["assess", "out", "--file", "../tool"], 5);
    run(&["assess", "out"], 0);
    for cmd in ["status", "next", "report", "validate"] {
        run(&[cmd, "out"], 0);
    }
    assert!(!d.join("SENTINEL").exists() && !d.join("read only/SENTINEL").exists());
    assert!(!d.join("out/main.py").exists());
}
#[test]
fn supplied_capture_regressions() {
    let tmp = setup();
    let d = tmp.path();
    let w = d.join("out");
    let run = |a: &[&str], c| cli(d, a, c);
    run(&INIT, 0);
    let write = |p: &str, s: &str| {
        let path = w.join(p);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, s).unwrap()
    };
    let put = |p: &str, v: Value| write(p, &v.to_string());
    let load = |p: &str| serde_json::from_slice::<Value>(&fs::read(w.join(p)).unwrap()).unwrap();
    put(
        "review.json",
        json!({"goal":"test","files":["main.py"],"benefit":"sample","features":[["x","run","main.py","stdio","verified","synthetic","none","keep","slice"]]}),
    );
    run(&["assess", "out", "--review", "out/review.json"], 0);
    let verify = ["verify", "out"];
    let import = ["import", "out", "--run", "trial"];
    run(&verify, 5);
    let evidence = "artifacts/evidence.json";
    let contract = "artifacts/contracts.json";
    for s in ["", "{}", "{", "{\"schema_version\":1,\"completed\":true}"] {
        write(evidence, s);
        run(&verify, 5);
    }
    write("blood/main.blood", "synthetic");
    write("fixtures/x", "abc");
    write("artifacts/contract.md", "test");
    let mut c = json!({"schema_version":1,"slice":"sample","cases":[],"policy":"exact","excluded":[],"properties":["P"]});
    put(contract, c.clone());
    run(&import, 5);
    c["cases"] = json!([{"id":"../x","property":"P","origin":"fixture"}]);
    put(contract, c.clone());
    run(&import, 5);
    c["cases"][0]["id"] = json!("x");
    put(contract, c.clone());
    let mut tools = json!({"schema_version":1,"source":["never-run"],"target":["never-run"],"environment":{},"runtime":"simulation","blood":"bad"});
    let path = "captures/trial/tools.json";
    put(path, tools.clone());
    run(&import, 3);
    let packaged = "blood 0.0.23 (#1b505c10, store vintage #ce5d0f30)";
    let release = "blood 0.0.23 (#304e45c1, store vintage #ce5d0f30)";
    for unknown in [
        "blood 0.0.23 (#00000000, store vintage #ce5d0f30)",
        "blood 0.0.23 (#304e45c1, store vintage #00000000)",
        "blood 0.0.24 (#304e45c1, store vintage #ce5d0f30)",
    ] {
        tools["blood"] = json!(unknown);
        put(path, tools.clone());
        run(&import, 3);
    }
    tools["blood"] = json!(packaged);
    put(path, tools.clone());
    let fill = |state: &str, code: i32| {
        for side in ["source", "target"] {
            let base = format!("captures/trial/{side}/x");
            for (f, s) in [("stdin", "abc"), ("stdout", "ok\n"), ("stderr", "")] {
                write(&format!("{base}/{f}"), s)
            }
            put(
                &format!("{base}/exit.json"),
                json!({"schema_version":1,"termination":state,"code":if side=="target"{code}else{0}}),
            )
        }
    };
    for state in [
        "timeout",
        "signaled",
        "truncated",
        "failed-to-launch",
        "unsupported",
    ] {
        fill(state, 0);
        run(&import, 5);
    }
    fill("exit", 1);
    run(&["baseline", "out", "--run", "trial"], 0);
    run(&import, 0);
    assert!(
        run(&verify, 4)["message"]
            .as_str()
            .unwrap()
            .contains("exit")
    );
    fs::rename(w.join("captures/trial"), w.join("captures/bad")).unwrap();
    fill("exit", 0);
    tools["blood"] = json!(release);
    put(path, tools.clone());
    fs::rename(w.join("captures/trial"), w.join("captures/fresh")).unwrap();
    run(&["baseline", "out", "--run", "fresh"], 0);
    run(&["import", "out", "--run", "fresh"], 0);
    run(&verify, 0);
    let old = load(evidence);
    assert_eq!(old["tools"]["blood"], release);
    tools["blood"] = json!(packaged);
    put("captures/fresh/tools.json", tools.clone());
    run(&verify, 5);
    tools["blood"] = json!(release);
    put("captures/fresh/tools.json", tools.clone());
    run(&verify, 0);
    for p in [
        "blood/main.blood",
        "fixtures/x",
        "captures/fresh/tools.json",
        "artifacts/contract.md",
        "captures/fresh/target/x/stdout",
    ] {
        let saved = fs::read(w.join(p)).unwrap();
        write(p, "changed");
        run(&verify, 5);
        fs::write(w.join(p), saved).unwrap();
    }
    c["policy"] = json!("json");
    put(contract, c.clone());
    run(&verify, 5);
    c["policy"] = json!("exact");
    put(contract, c);
    let mut fake = old.clone();
    fake["completed"] = json!(true);
    put(evidence, fake);
    run(&verify, 5);
    put(evidence, old);
    fs::write(d.join("read only/main.py"), "dirty").unwrap();
    run(&verify, 5);
    assert!(
        run(&["next", "out"], 0)["next"]
            .as_str()
            .unwrap()
            .contains("stale source")
    );
    fs::write(d.join("read only/main.py"), "open('SENTINEL','w').close()").unwrap();
    run(&verify, 0);
    fs::remove_file(w.join("captures/fresh/source/x/stdout")).unwrap();
    run(&verify, 5);
}
#[test]
fn install_locally() {
    let tmp = setup();
    let d = tmp.path();
    cli(d, &INIT, 0);
    let args = ["install", "out"];
    assert_eq!(
        cli(d, &["install", "out", "--agent", "claux"], 0)["created"],
        0
    );
    let entry = d.join("out/.claude/skills/rib-port/SKILL.md");
    fs::create_dir_all(entry.parent().unwrap()).unwrap();
    fs::write(&entry, "mine").unwrap();
    cli(d, &args, 5);
    assert!(!d.join("out/.agents").exists());
    assert_eq!(fs::read_to_string(&entry).unwrap(), "mine");
    fs::remove_file(entry).unwrap();
    assert_eq!(cli(d, &args, 0)["created"], 42);
    assert_eq!(cli(d, &args, 0)["created"], 0);
    for root in [".agents", ".claude"] {
        let p = d.join("out").join(root).join("skills/rib-port");
        assert!(p.join("../../../skills/rib-port/SKILL.md").is_file());
    }
}

#[test]
fn donor_offline() {
    let tmp = setup();
    let d = tmp.path();
    let run = |a: &[&str], c| cli(d, a, c);
    run(&["compatibility", "validate"], 0);
    run(
        &[
            "recheck",
            "--baseline",
            "missing",
            "--toolchain",
            "blood",
            "--output",
            "new",
        ],
        5,
    );
    run(&["corpus", "run", "top", "--output", "missing-tools"], 3);
    run(&INIT, 0);
    let answer = run(
        &[
            "assess",
            "out",
            "--file",
            "main.py",
            "--capability",
            "top.ORDER",
            "--requirement",
            "Unicode collation",
        ],
        0,
    );
    assert_eq!(answer["decision"], "investigate");
    let dry = run(&["eval", "dry-run", "dns"], 0);
    assert_eq!(dry["arms"].as_array().unwrap().len(), 4);
    assert_eq!(
        dry["trials"][1]["measurements"]["independently_accepted"],
        false
    );
    let context = run(&["context", "rib-verify"], 0).to_string();
    assert!(context.contains("rib-verify") && !context.contains("guides/go.md"));
    let mut m: Value =
        serde_json::from_slice(&fs::read(d.join("out/migration.json")).unwrap()).unwrap();
    m["catalog"] = json!("e34474a1c10d8f62c17291f5bf8f3d3c164d3356e218370103481de7e2adff71");
    m["version"] = json!("0.1.0");
    fs::write(d.join("out/migration.json"), m.to_string()).unwrap();
    run(&["status", "out"], 0);
    assert_eq!(
        fs::read_to_string(d.join("out/migration.json")).unwrap(),
        m.to_string()
    );
    assert!(!d.join("read only/SENTINEL").exists());
}

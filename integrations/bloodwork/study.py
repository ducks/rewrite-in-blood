"""Prepare matched Bloodwork inputs or compare trusted, independently graded records."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess


def digest(data):
    return hashlib.sha256(data).hexdigest()


def require(ok, message):
    if not ok:
        raise ValueError(message)


def read(root, name):
    p = root
    for component in name.split("/"):
        p = p / component
        require(not p.is_symlink(), f"symlink {name}")
    require(p.is_file() and p.stat().st_size <= 2**20, f"invalid {name}")
    return p.read_bytes()


def material(cli, *args):
    raw = subprocess.check_output([cli, "context", *args, "--json"], timeout=10)
    items = json.loads(raw)["data"]
    for item in items:
        require(digest(item["body"].encode()) == item["sha256"], "context drift")
    return "\n".join(item["body"] for item in items).encode()


def prepare(cli, bundle, out):
    checks = json.loads(read(bundle, "checksums.json"))

    def checked(name):
        data = read(bundle, name)
        require(checks[name] == digest(data), f"Bloodwork checksum mismatch for {name}")
        return data

    evaluation = json.loads(checked("evaluation.json"))
    raw = checked("workspace/task.json")
    task = json.loads(raw)
    require(evaluation["schema"] == 1 and evaluation["language"] == "blood" and
            evaluation["task"] == task["id"] and evaluation["correct"] is None and
            evaluation["condition"] == "A" and task["public"], "expected fresh Bloodwork eval prepare")
    public = {"task.json": raw}
    if task.get("spec"):
        for name in ["SPEC.md", "scenario.json"]:
            public[name] = checked("workspace/" + name)
    guide = material(cli, "rib-port", "--with", "rib-testing")
    official = material(cli, "blood")
    out.mkdir()
    for letter in "ABCD":
        folder = out / letter
        workspace = folder / "workspace"
        workspace.mkdir(parents=True)
        files = public.copy()
        if letter in "BD":
            files["migration.md"] = guide
        if letter in "CD":
            files["official.md"] = official
        for name, data in files.items():
            (workspace / name).write_bytes(data)
        # Preserve Bloodwork's simulated marker and unknowns until a separate evaluator runs.
        record = dict(evaluation, condition=letter,
                      documentation_sha256=digest(guide) if letter in "BD" else None,
                      skill_sha256=digest(official) if letter in "CD" else None)
        (folder / "template.json").write_text(json.dumps(record, indent=2))
    manifest = dict(schema=1, task=task["id"], source_evaluation=digest(checked("evaluation.json")),
                    public={n:digest(v) for n,v in public.items()},
                    guide=digest(guide), official=digest(official))
    (out / "study.json").write_text(json.dumps(manifest, indent=2))
    return manifest


def compare(root):
    m = json.loads(read(root, "study.json"))
    controls = ("model", "provider", "model_version", "harness", "token_budget",
                "context_window", "wall_budget_s")
    scores = {}
    fixed = None
    for letter in "ABCD":
        files = m["public"].copy()
        require(set(files) in ({"task.json"}, {"task.json", "SPEC.md", "scenario.json"}),
                "unexpected task assets")
        if letter in "BD":
            files["migration.md"] = m["guide"]
        if letter in "CD":
            files["official.md"] = m["official"]
        prefix = f"{letter}/workspace"
        for name, sha in files.items():
            require(digest(read(root, f"{prefix}/{name}")) == sha, "workspace drift")
        require({p.name for p in (root / prefix).iterdir()} == set(files), "unexpected context")
        r = json.loads(read(root, f"{letter}/evaluation.json"))
        require(r["schema"] == 1 and r["simulated"] is False and r["task"] == m["task"]
                and r["condition"] == letter and r["language"] == "blood", "ungraded or wrong arm")
        require(r["documentation_sha256"] == files.get("migration.md") and
                r["skill_sha256"] == files.get("official.md"), "wrong context hashes")
        settings = {key:r[key] for key in controls}
        require(all(settings.values()) and (fixed is None or fixed == settings), "unmatched controls")
        fixed = settings
        score = r["acceptance_rate"]
        require(type(score) in (float, int) and 0 <= score <= 1, "missing acceptance rate")
        scores[letter] = score
    return dict(task=m["task"], controls=fixed, acceptance_rates=scores,
                guide_delta=scores["B"]-scores["A"],
                guide_delta_with_official=scores["D"]-scores["C"],
                scope="one supplied matched set, unauthenticated and descriptive only")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    p = commands.add_parser("prepare")
    p.add_argument("bundle", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--cli", default="rewrite-in-blood")
    commands.add_parser("compare").add_argument("study", type=Path)
    args = parser.parse_args()
    try:
        result = compare(args.study) if args.action == "compare" else prepare(args.cli, args.bundle, args.output)
        print(json.dumps(result, indent=2))
    except (ValueError, OSError, KeyError, TypeError, subprocess.SubprocessError) as exc:
        parser.error(str(exc))

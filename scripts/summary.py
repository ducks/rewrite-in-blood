"""Export public results from the first clean runs only. Review before sharing."""
from pathlib import Path
import json
import sys

base = Path(sys.argv[1])
for example in ("python-order", "rust-lease", "go-dispatch"):
    project = base / (example + "-0")
    metadata = json.loads((project/"migration.json").read_bytes())
    record = {key: metadata[key] for key in ("version","upstream","catalog")}
    record.update(schema_version=1, slice=example)
    for run in ("negative", "repaired"):
        data = json.loads((project/"artifacts/history"/(run+".json")).read_bytes())
        record[run] = {key:data[key] for key in ("summary","target","tools")}
        record[run]["decisions"] = {case["case"]["id"]: case["decision"] for case in data["cases"]}
        for key in ("source","contract","spec","policy"):
            assert record.setdefault(key,data[key]) == data[key]
    (Path("docs/evidence")/(example+".json")).write_text(json.dumps(record, indent=2)+"\n")

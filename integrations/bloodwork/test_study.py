"""Offline adapter self-test. All generated records are synthetic."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from study import prepare, compare, digest


class Study(unittest.TestCase):
    def test_controls(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "workspace").mkdir()
            checks = {}
            for name, obj in [
                ("workspace/task.json", dict(id="test", public=[1])),
                ("evaluation.json", dict(task="test", schema=1, simulated=True,
                                         language="blood", correct=None, condition="A"))]:
                data = json.dumps(obj).encode()
                (root/name).write_bytes(data)
                checks[name] = digest(data)
            (root/"checksums.json").write_text(json.dumps(checks))
            out = root/"study"
            prepare(sys.argv[1],root,out)
            for letter in "ABCD":
                folder = out/letter
                self.assertEqual((folder/"workspace/official.md").exists(), letter in "CD")
                self.assertEqual((folder/"workspace/migration.md").exists(), letter in "BD")
                r = json.loads((folder/"template.json").read_text())
                path = folder/"evaluation.json"
                r.update(model="test", model_version="test", provider="test", harness="test",
                         token_budget=1, wall_budget_s=1, context_window=1, acceptance_rate=0.5)
                path.write_text(json.dumps(r))
                if letter == "A":
                    with self.assertRaisesRegex(ValueError,"ungraded"):
                        compare(out)
                r["simulated"] = False
                path.write_text(json.dumps(r))
            self.assertEqual(compare(out)["guide_delta"], 0)
            path.write_text(json.dumps(dict(r, model="other")))
            with self.assertRaisesRegex(ValueError,"controls"):
                compare(out)
            (out/"B/workspace/migration.md").write_text("changed")
            with self.assertRaisesRegex(ValueError,"drift"):
                compare(out)


if __name__ == "__main__":
    unittest.main(argv=[sys.argv[0]])

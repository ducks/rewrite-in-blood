"""Portable controls. No compiler or candidate required."""
import tempfile
import unittest
from pathlib import Path

from compare import GENS, classify
from lab import (HERE, SCOPE, STEPS, check_context, digest, envelope, files,
                 load, observed, save, source_id)
from run import blood, report


class Controls(unittest.TestCase):
    def setUp(self):
        folder=tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.d=Path(folder.name)

    def test_missing_and_inverted_prerequisites(self):
        entries=[dict(path=p,body=p,sha256=digest(p.encode())) for p in STEPS]
        check_context(entries)
        for fault in (entries[1:], [entries[1],entries[0],*entries[2:]],entries+entries[:1]):
            with self.assertRaisesRegex(ValueError,"prerequisite order"):
                check_context(fault)

    def test_observations(self):
        good=observed((0,b"correct",b""))
        for bad in ((1,b"correct",b""),(0,b"correct",b"error"),(0,b"correct\n",b"")):
            self.assertNotEqual(observed(bad),good)
        for contents in [(-9,b"",b""),(0,b"{}",b"unexpected")]:
            with self.assertRaises(ValueError):
                envelope(contents)

    def test_attribution(self):
        for values,label in [
            (["review","review","review"],"inherited contract failure"),
            (["stale","review","stale"],"G1-only regression"),
            (["stale","stale","review"],"new G2 drift"),
            (["review","conflict","conflict"],"shared divergence"),
            (["ok","ok","failed"],"execution failure"),
            (["ok","ok","unavailable"],"missing feature"),
            (["unknown","ok","ok"],"inconclusive")]:
            self.assertEqual(classify(values,[v=="stale" for v in values]),label)

    def test_subject_boundary(self):
        s=self.d/"subject"
        s.mkdir()
        (s/"files.txt").write_text("main.rs")
        p=s/"main.rs"
        p.write_text("fn a() {}")
        first=source_id(s)
        p.write_text("fn b() {}")
        self.assertNotEqual(source_id(s),first)
        (s/"answer.blood").write_text("excluded")
        with self.assertRaisesRegex(ValueError,"allowlist"):
            source_id(s)
        (s/"escape").symlink_to(self.d)
        with self.assertRaisesRegex(ValueError,"link"):
            files(s)

    def test_collisions_and_rebuilds(self):
        src=HERE.parents[1]/"ports/blood/g1"
        with self.assertRaisesRegex(ValueError,"absent"):
            blood(self.d,"G2",None)
        save(self.d/"B/inputs.json",{})
        (self.d/"G1").mkdir()
        (self.d/"G1/main.blood").write_bytes((src/"main.blood").read_bytes())
        with self.assertRaisesRegex(ValueError,"G1 rebuild"):
            blood(self.d,"G2",src)
        save(self.d/"G0/reference/predictions.json",{})
        with self.assertRaises(FileExistsError):
            blood(self.d,"G1",src)

    def test_zero_and_recorded_denominators(self):
        save(self.d/"zero",dict(denominator=0,cases=[]))
        with self.assertRaisesRegex(ValueError,"no complete"):
            report(self.d/"zero")
        record=load(HERE/"recorded/summary.json")
        self.assertEqual(len(record["cases"]),record["denominator"])
        self.assertEqual(len(SCOPE["native_targets"])+len(SCOPE["outside_native"]),30)
        for i,g in enumerate(GENS):
            self.assertEqual(sum(r["correct"][i] for r in record["cases"]),record["independent"][g])


if __name__=="__main__":
    unittest.main()

"""Integrity checks for the native evidence ZIP."""
import json
from pathlib import Path
import tempfile
import unittest
from zipfile import ZipFile

import evidence


class Bundle(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name) / "native.zip"
        self.files = dict.fromkeys(evidence.FILES, b"fixture")
        self.commit = "a" * 40

    def write(self, corrupt=None, **metadata):
        info = {
            "schema": 1, "source": self.commit, "rattle": "b" * 40,
            "bazel_sha256": "c" * 64, "compiler_sha256": "d" * 64,
            "target": "//examples/status",
            "sha256": {k: evidence.digest(v) for k, v in self.files.items()},
        }
        info.update(metadata)
        with ZipFile(self.path, "w") as archive:
            for name, data in self.files.items():
                archive.writestr(name, b"changed" if name == corrupt else data)
            archive.writestr("evidence.json", json.dumps(info))

    def reference(self):
        self.write()
        reference = self.path
        self.path = reference.with_name("second.zip")
        return reference

    def test_compare_repacked(self):
        first = self.reference()
        self.write()
        with ZipFile(self.path, "a") as archive:
            archive.comment = b"another runner"
        self.assertNotEqual(first.read_bytes(), self.path.read_bytes())
        self.assertEqual(set(evidence.compare(first, self.path, self.commit)), set(evidence.FILES))

    def test_compare_inputs(self):
        first = self.reference()
        for key, size in [("rattle", 40), ("compiler_sha256", 64), ("bazel_sha256", 64)]:
            with self.subTest(key=key):
                self.write(**{key: "f" * size})
                with self.assertRaisesRegex(ValueError, key):
                    evidence.compare(first, self.path, self.commit)

    def test_compare_valid_but_different_outputs(self):
        first = self.reference()
        for name in ("osc7501.theorem", "osc7501.typing", "osc7501.rtb", "status"):
            with self.subTest(name=name):
                self.files[name] = b"different"
                self.files["status.verdict"] = self.files["status"]
                self.write()
                with self.assertRaisesRegex(ValueError, "Different native outputs: " + name):
                    evidence.compare(first, self.path, self.commit)
                self.files[name] = b"fixture"

    def test_compare_validates_each_bundle(self):
        first = self.reference()
        self.write("osc7501.rtb")
        for pair in [(first, self.path), (self.path, first)]:
            with self.assertRaisesRegex(ValueError, "Invalid artifact"):
                evidence.compare(*pair, self.commit)

    def test_revision(self):
        self.write()
        self.assertEqual(evidence.verify(self.path, self.commit)["source"], self.commit)
        with self.assertRaisesRegex(ValueError, "metadata"):
            evidence.verify(self.path, "e" * 40)

    def test_modified_proof(self):
        self.write("osc7501.theorem")
        with self.assertRaisesRegex(ValueError, "Invalid artifact"):
            evidence.verify(self.path, self.commit)

    def test_missing_typing(self):
        del self.files["osc7501.typing"]
        self.write()
        with self.assertRaisesRegex(ValueError, "files"):
            evidence.verify(self.path, self.commit)

    def test_empty_proof(self):
        self.files["osc7501.theorem"] = b""
        self.write()
        with self.assertRaisesRegex(ValueError, "Invalid artifact"):
            evidence.verify(self.path, self.commit)

    def test_verdict_mismatch(self):
        self.files["status"] = b"different"
        self.write()
        with self.assertRaisesRegex(ValueError, "verdict"):
            evidence.verify(self.path, self.commit)


if __name__ == "__main__":
    unittest.main()

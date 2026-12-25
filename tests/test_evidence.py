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

    def write(self, corrupt=None):
        info = {
            "schema": 1, "source": self.commit, "rattle": "b" * 40,
            "bazel_sha256": "c" * 64, "compiler_sha256": "d" * 64,
            "target": "//examples/status",
            "sha256": {k: evidence.digest(v) for k, v in self.files.items()},
        }
        with ZipFile(self.path, "w") as archive:
            for name, data in self.files.items():
                archive.writestr(name, b"changed" if name == corrupt else data)
            archive.writestr("evidence.json", json.dumps(info))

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

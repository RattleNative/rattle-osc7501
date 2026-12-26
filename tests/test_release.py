"""Exercise release checks in a disposable Git repository."""
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

from consumer import archive_version


class Packaging(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        (self.root / "tools").mkdir()
        self.script = self.root / "tools/package-source.sh"
        shutil.copy(Path(__file__).resolve().parents[1] / "tools/package-source.sh", self.script)
        self.git("init", "-q")
        self.git("config", "user.name", "Test")
        self.git("config", "user.email", "test@example.invalid")
        self.git("config", "commit.gpgsign", "false")
        self.git("config", "tag.gpgsign", "false")

    def git(self, *args):
        subprocess.run(["git", *args], cwd=self.root, check=True)

    def commit(self, version):
        (self.root / "MODULE.bazel").write_text(
            f'module(name = "rattle_osc7501", version = "{version}")\n')
        self.git("add", "MODULE.bazel")
        self.git("commit", "-qm", version)

    def test_stable_and_candidate(self):
        for version in ["0.12.0", "1.0.0-rc.1", "1.0.0-rc.12", "1.0.0"]:
            self.commit(version)
            tag = "v" + version
            self.git("tag", tag)
            for ref in [tag, "HEAD"]:
                subprocess.check_output([self.script, ref])
                path = self.root / f"build/source/{ref}/rattle_osc7501-{version}.tar.gz"
                self.assertTrue(path.is_file())
                self.assertEqual(archive_version(path), version)

    def test_reject_bad_versions_and_wrong_tag(self):
        self.commit("1.0.0-rc.1")
        self.git("tag", "v1.0.0")
        with self.assertRaises(subprocess.CalledProcessError):
            subprocess.check_output([self.script, "v1.0.0"], stderr=subprocess.STDOUT)
        for version in ["1.0.0-rc.0", "1.0.0-rc.01", "1.0.0-rc", "01.0.0", "1.0.0/../../x"]:
            with self.subTest(version=version):
                self.commit(version)
                with self.assertRaises(subprocess.CalledProcessError):
                    subprocess.check_output([self.script, "HEAD"], stderr=subprocess.STDOUT)
                with self.assertRaises(ValueError):
                    archive_version(Path(f"rattle_osc7501-{version}.tar.gz"))


if __name__ == "__main__":
    unittest.main()

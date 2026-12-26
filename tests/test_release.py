"""Exercise release checks in a disposable Git repository."""
from contextlib import chdir
from pathlib import Path
import hashlib
import shutil
import subprocess
import tempfile
import unittest

from consumer import archive_version
import release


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


    def test_reject_wrong_source_even_with_fresh_checksum(self):
        self.commit("1.0.0-rc.1")
        subprocess.check_output([self.script, "HEAD"])
        path = self.root / "build/source/HEAD/rattle_osc7501-1.0.0-rc.1.tar.gz"
        with chdir(self.root):
            release.check_archive(path, "HEAD")
            path.with_suffix(".gz.sha256").write_text("bad")
            with self.assertRaisesRegex(ValueError, "checksum"):
                release.check_archive(path, "HEAD")
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            path.with_suffix(".gz.sha256").write_text(f"{digest}  {path.name}\n")
            self.commit("1.0.0")
            with self.assertRaisesRegex(ValueError, "committed source"):
                release.check_archive(path, "HEAD")


class Readiness(unittest.TestCase):
    def test_package_versions(self):
        module = 'module(name = "rattle_osc7501", version = "1.0.0-rc.1")'
        manifest = '[package]\nname = "osc7501"\nversion = "1.0.0-rc.1"'
        lock = manifest.replace("[package]", "[[package]]")
        self.assertEqual(release.versions(module, manifest, lock), "1.0.0-rc.1")
        for i in range(3):
            files = [module, manifest, lock]
            files[i] = files[i].replace("-rc.1", "")
            with self.assertRaisesRegex(ValueError, "versions"):
                release.versions(*files)

    def test_latest_success_for_every_workflow(self):
        runs = [dict(databaseId=i, workflowName=name, headSha="abc", event="push",
                     headBranch="main", status="completed", conclusion="success")
                for i, name in enumerate(release.WORKFLOWS)]
        self.assertEqual(len(release.required_runs(runs, "abc", "main")), 4)
        for change in [dict(headSha="other"), dict(event="pull_request"), dict(headBranch="v1.0.0"),
                       dict(status="queued"), dict(conclusion="failure"), dict(conclusion="cancelled")]:
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, "Native Rattle"):
                release.required_runs([dict(runs[0], **change), *runs[1:]], "abc", "main")
        with self.assertRaisesRegex(ValueError, "Native Rattle"):
            release.required_runs([dict(runs[0], databaseId=99, conclusion="failure"), *runs],
                                  "abc", "main")


if __name__ == "__main__":
    unittest.main()

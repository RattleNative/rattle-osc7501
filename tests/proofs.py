"""Check that Rattle rejects deliberately broken specifications and code."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BAZEL = os.getenv("BAZEL", "../rattle/rattle/build/bazel")


def reject(path, old, new, diagnostic):
    # Use a new Bazel package so a failed check never edits the library.
    with tempfile.TemporaryDirectory(dir=ROOT, prefix="proof_check_") as directory:
        package = Path(directory)
        shutil.copytree(ROOT / "osc7501", package, dirs_exist_ok=True)
        source = package / path
        text = source.read_text()
        if text.count(old) != 1:
            raise RuntimeError(f"Expected exactly one mutation site in {path}")
        source.write_text(text.replace(old, new))
        result = subprocess.run(
            [BAZEL, "build", "--jobs=" + os.getenv("BAZEL_JOBS", "6"),
             f"//{package.name}:osc7501"],
            cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
        )
        if (result.returncode != 1 or path not in result.stdout
                or diagnostic not in result.stdout):
            raise RuntimeError(f"Unexpected proof result for {path}\n{result.stdout}")
        print(f"Rejected the mutation in {path}")


if __name__ == "__main__":
    reject("specs/Base64.antt", "recover (emit xs) ≡ xs", "recover (emit xs) ≡ []",
           "the goal does not follow")
    reject("src/lib.rt", "n <= 4088", "n <= 4089", "`count_body` has goals")
    reject("src/records.rt", "crate::State::Idle => !drop_idle", "crate::State::Idle => drop_idle",
           "`records-survives` has goals")

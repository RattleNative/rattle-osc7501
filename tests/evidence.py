"""Package and check the outputs from the native status verdict without executing downloads."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
from zipfile import ZipFile, ZIP_DEFLATED

FILES = {
    "osc7501.theorem": "osc7501/osc7501.theorem",
    "osc7501.typing": "osc7501/osc7501.typing",
    "osc7501.rtb": "osc7501/osc7501.rtb",
    "status": "examples/status/status",
    "status.verdict": "examples/status/status.verdict",
}


def revision(path="."):
    return subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=path, text=True).strip()


def digest(data):
    return hashlib.sha256(data).hexdigest()


def export(path, bazel):
    toolchain = Path("../rattle/rattle")
    manifest = {
        "schema": 1,
        "source": revision(),
        "rattle": revision(toolchain),
        "compiler_sha256": digest((toolchain / "build/rattle").read_bytes()),
        "bazel_sha256": digest(Path(bazel).read_bytes()),
        "target": "//examples/status",
        "sha256": {},
    }
    path.parent.mkdir(parents=True, exist_ok=True)
    with ZipFile(path, "w", ZIP_DEFLATED) as archive:
        for name, relative in FILES.items():
            data = (Path("bazel-bin") / relative).read_bytes()
            manifest["sha256"][name] = digest(data)
            archive.writestr(name, data)
        archive.writestr("evidence.json", json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    verify(path, manifest["source"])


def verify(path, commit):
    with ZipFile(path) as archive:
        if sorted(archive.namelist()) != sorted([*FILES, "evidence.json"]):
            raise ValueError("Unexpected evidence files")
        info = json.loads(archive.read("evidence.json"))
        if (info["schema"] != 1 or info["source"] != commit or info["target"] != "//examples/status"
                or not re.fullmatch("[0-9a-f]{40}", info["rattle"])
                or not all(re.fullmatch("[0-9a-f]{64}", info[key])
                           for key in ("compiler_sha256", "bazel_sha256"))):
            raise ValueError("Unexpected evidence metadata")
        for name in FILES:
            data = archive.read(name)
            if not data or digest(data) != info["sha256"][name]:
                raise ValueError(f"Invalid artifact: {name}")
        if info["sha256"]["status"] != info["sha256"]["status.verdict"]:
            raise ValueError("Executable differs from verdict")
        return info


def compare(first, second, commit):
    """Compare verified build inputs and outputs independently of ZIP metadata."""
    left, right = (verify(path, commit) for path in (first, second))
    inputs = [key for key in ("rattle", "compiler_sha256", "bazel_sha256")
              if left[key] != right[key]]
    if inputs:
        raise ValueError("Different build inputs: " + ", ".join(inputs))
    changed = [name for name in FILES if left["sha256"][name] != right["sha256"][name]]
    if changed:
        raise ValueError("Different native outputs: " + ", ".join(changed))
    return left["sha256"]

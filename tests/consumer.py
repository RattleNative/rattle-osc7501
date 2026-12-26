"""Run the packaged status example as an independent Bzlmod consumer."""
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tarfile
import tempfile

RATTLE = Path(__file__).resolve().parents[2] / "rattle/rattle"


def archive_version(archive):
    number = r"(?:0|[1-9][0-9]*)"
    match = re.fullmatch(rf"rattle_osc7501-({number}\.{number}\.{number}(?:-rc\.[1-9][0-9]*)?)\.tar\.gz",
                         archive.name)
    if not match:
        raise ValueError(f"Unexpected source archive name: {archive.name}")
    return match.group(1)


def check(archive, tmp):
    version = archive_version(archive)
    prefix = f"rattle_osc7501-{version}"
    digest = hashlib.sha256(archive.read_bytes()).digest()
    integrity = "sha256-" + base64.b64encode(digest).decode("ascii")

    registry = tmp / "registry"
    entry = registry / "modules/rattle_osc7501" / version
    entry.mkdir(parents=True)
    (registry / "bazel_registry.json").write_text("{}")
    (entry.parent / "metadata.json").write_text(json.dumps({"versions": [version]}))
    (entry / "source.json").write_text(json.dumps({
        "url": archive.as_uri(),
        "strip_prefix": prefix,
        "integrity": integrity,
    }))

    project = tmp / "consumer"
    (project / "src").mkdir(parents=True)
    with tarfile.open(archive) as source:
        (entry / "MODULE.bazel").write_bytes(source.extractfile(f"{prefix}/MODULE.bazel").read())
        example = source.extractfile(f"{prefix}/examples/status/src/main.rs")
        (project / "src/main.rs").write_bytes(example.read())

    (project / "MODULE.bazel").write_text(f'''module(name = "consumer")
bazel_dep(name = "rattle_osc7501", version = "{version}")
bazel_dep(name = "rattle")
local_path_override(module_name = "rattle", path = {json.dumps(str(RATTLE))})
''')
    (project / "BUILD.bazel").write_text('''load("@rattle//bazel:rules.bzl", "rattle_binary")

rattle_binary(
    name = "status",
    deps = ["@rattle_osc7501//osc7501", "@rattle//library/std"],
)
''')
    bazel = [RATTLE / "build/bazel", "--batch", "--ignore_all_rc_files",
             f"--output_base={tmp / 'output'}"]
    registries = [f"--registry={registry.as_uri()}", "--registry=https://bcr.bazel.build"]
    repo = subprocess.check_output(
        [*bazel, "mod", "show_repo", "@rattle_osc7501", *registries], cwd=project, text=True,
    )
    print(repo, flush=True)
    if archive.as_uri() not in repo or integrity not in repo:
        raise RuntimeError("Bazel did not resolve the expected source archive")
    output = subprocess.check_output(
        [*bazel, "run", *registries, "--jobs=" + os.getenv("BAZEL_JOBS", "4"), "//:status"],
        cwd=project, text=True,
    )
    if output.strip() != "working: 40%":
        raise RuntimeError(f"Unexpected status output: {output!r}")
    print(output, end="")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        check(args.archive.resolve(), Path(directory))

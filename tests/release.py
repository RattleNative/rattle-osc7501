"""Check an exact source preview or tag. This command never publishes."""
import argparse
import gzip
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import tomllib

from consumer import archive_version
import evidence

ROOT = Path(__file__).resolve().parents[1]
WORKFLOWS = ("Native Rattle", "Source archive", "Shared source coverage", "WebAssembly")


def versions(module, manifest, lock):
    match = re.search(r'^module\(name = "rattle_osc7501", version = "([^"]+)"\)$', module, re.M)
    if not match:
        raise ValueError("Missing rattle_osc7501 module version")
    version = match[1]
    if archive_version(Path(f"rattle_osc7501-{version}.tar.gz")) != version:
        raise ValueError("Invalid module version")
    crate = tomllib.loads(manifest)["package"]
    locked = [p["version"] for p in tomllib.loads(lock)["package"] if p["name"] == "osc7501"]
    if crate["name"] != "osc7501" or crate["version"] != version or locked != [version]:
        raise ValueError("Bazel, Cargo and lockfile versions must agree")
    return version


def check_archive(path, commit):
    sha = hashlib.sha256(path.read_bytes()).hexdigest()
    if path.with_suffix(".gz.sha256").read_text() != f"{sha}  {path.name}\n":
        raise ValueError("Source checksum mismatch")
    prefix = f"rattle_osc7501-{archive_version(path)}/"
    expected = subprocess.check_output(["git", "archive", "--format=tar", "--prefix=" + prefix, commit])
    if gzip.decompress(path.read_bytes()) != expected:
        raise ValueError("Archive differs from the committed source")


def required_runs(runs, commit, branch):
    selected = {}
    for run in runs:
        if (run["headSha"] == commit and run["event"] == "push"
                and run["headBranch"] == branch and run["workflowName"] in WORKFLOWS):
            name = run["workflowName"]
            if name not in selected or run["databaseId"] > selected[name]["databaseId"]:
                selected[name] = run
    missing = [name for name in WORKFLOWS if name not in selected
               or selected[name]["status"] != "completed" or selected[name]["conclusion"] != "success"]
    if missing:
        raise ValueError("Missing or unsuccessful workflow: " + ", ".join(missing))
    return selected


def check_ci(commit, branch):
    fields = "databaseId,workflowName,headSha,event,headBranch,status,conclusion"
    runs = subprocess.check_output(["gh", "run", "list", "--commit", commit, "--event", "push",
                                    "--limit", "100", "--json", fields])
    selected = required_runs(json.loads(runs), commit, branch)
    for name, run in selected.items():
        print(f"{name} passed in run {run['databaseId']}")
    native = str(selected["Native Rattle"]["databaseId"])
    with tempfile.TemporaryDirectory() as folder:
        paths = []
        for prefix in ("native", "rebuild"):
            dest = Path(folder) / prefix
            subprocess.run(["gh", "run", "download", native, "-n", f"{prefix}-{commit}",
                            "-D", dest], check=True)
            paths.append(dest / "native-evidence.zip")
        hashes = evidence.compare(*paths, commit)
        print(f"Matched {len(hashes)} native outputs across runners")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("revision", nargs="?", default="HEAD", help="HEAD or the tag at HEAD")
    parser.add_argument("--ci", action="store_true", help="require successful GitHub push runs and both evidence ZIPs")
    args = parser.parse_args()
    os.chdir(ROOT)
    commit = evidence.revision()
    if subprocess.check_output(["git", "status", "--porcelain", "--untracked-files=no"]):
        raise ValueError("Commit tracked changes before checking a release")
    version = versions(*(Path(p).read_text() for p in ("MODULE.bazel", "wasm/Cargo.toml", "wasm/Cargo.lock")))
    if args.revision != "HEAD":
        if args.revision != "v" + version:
            raise ValueError("Tag must match the package version")
        tagged = subprocess.check_output(["git", "rev-parse", f"refs/tags/{args.revision}^{{commit}}"], text=True)
        if tagged.strip() != commit:
            raise ValueError("Tag does not point to HEAD")
    subprocess.run(["tools/package-source.sh", args.revision], check=True)
    path = ROOT / "build/source" / args.revision / f"rattle_osc7501-{version}.tar.gz"
    check_archive(path, commit)
    print(f"Verified {path.name} at {commit}")
    if args.ci:
        check_ci(commit, "main" if args.revision == "HEAD" else args.revision)


if __name__ == "__main__":
    main()

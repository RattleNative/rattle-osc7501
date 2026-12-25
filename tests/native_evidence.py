"""Check the native status verdict after check.sh, using the same Bazel configuration."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess

import evidence

ROOT = Path(__file__).resolve().parents[1]
BAZEL = os.getenv("BAZEL", "../rattle/rattle/build/bazel")


def require(condition, description):
    if not condition:
        raise RuntimeError(description)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--export", type=Path, help="save verified native artifacts to a ZIP")
    mode.add_argument("--verify", type=Path, help="check a ZIP against HEAD without executing it")
    mode.add_argument("--compare", nargs=2, type=Path, metavar=("FIRST", "SECOND"),
                      help="verify two builds of HEAD and compare all native artifacts")
    options = parser.parse_args()
    os.chdir(ROOT)
    if options.compare:
        hashes = evidence.compare(*options.compare, evidence.revision())
        print("### Reproduced native outputs")
        for name, digest in hashes.items():
            print(f"- `{name}` matches SHA-256 `{digest}`")
        return
    if options.verify:
        print(json.dumps(evidence.verify(options.verify, evidence.revision()), indent=2))
        return
    graph = subprocess.check_output([
        BAZEL, "aquery", 'mnemonic("RattleVerdict", //examples/status)', "--output=jsonproto",
    ])
    actions = json.loads(graph).get("actions", [])
    require(len(actions) == 1, "Expected one RattleVerdict for //examples/status")
    args = actions[0]["arguments"]
    for name in ("osc7501/osc7501.rtb", "osc7501/osc7501.typing", "bazel/checked_linux_logic"):
        require(any(arg.endswith("/" + name) for arg in args), f"Verdict lacks {name}")
    for suffix in ("theorem", "typing"):
        require(Path(f"bazel-bin/osc7501/osc7501.{suffix}").stat().st_size, f"Empty {suffix}")

    path = Path("bazel-bin/examples/status/status")
    require(not path.with_suffix(".verdict.axioms").exists(), "Review native axioms before claiming coverage")
    image = path.read_bytes()
    require(image == path.with_suffix(".verdict").read_bytes(), "Published executable differs from verdict")
    require(image[:6] == b"\x7fELF\x02\x01" and image[18:20] == b"\x3e\x00", "Expected x86-64 ELF")
    require(subprocess.check_output([path]) == b"working: 40%\n", "Unexpected status example output")

    if options.export:
        evidence.export(options.export, BAZEL)

    print("### Native proof evidence")
    print()
    print("- The status verdict includes osc7501 bodies, typing and checked Linux logic.")
    print("- The executed x86-64 ELF matches the verdict output. No foreign axiom list was emitted.")
    print(f"- Executable SHA-256 `{hashlib.sha256(image).hexdigest()}`")
    print("- Backend guarantees depend on the Rattle compiler and x86/Linux model assumptions.")


if __name__ == "__main__":
    main()

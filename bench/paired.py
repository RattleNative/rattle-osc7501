"""Compare two prebuilt public decoder suites on the same host, alternating run order."""
import argparse
from pathlib import Path
from statistics import median
import subprocess
import sys

from track import CASES, parse


def paired(before, after, pairs, case, run=subprocess.check_output):
    binary, args, expected = case
    rows = {name: ([], []) for name in expected}
    roots = (before, after)
    reference = None
    for i in range(pairs):
        for side in ((0, 1) if i % 2 == 0 else (1, 0)):
            output = run([roots[side] / binary, *args], text=True)
            times, sums = parse(output, int(args[0]), expected)
            if reference is None:
                reference = sums
            elif sums != reference:
                raise ValueError("checksum changed across builds or samples")
            for name, value in times.items():
                rows[name][side].append(value)
    return rows


def summary(name, old, new, github=False):
    if not old or len(old) != len(new):
        raise ValueError("expected equal nonempty sample sets")
    a, b = median(old), median(new)
    wins = sum(y < x for x, y in zip(old, new))
    losses = sum(y > x for x, y in zip(old, new))
    pairs = len(old)
    delta = f"{(b / a - 1) * 100:+.1f}%"
    # Require both a material median shift and a consistent direction.
    flag = pairs >= 20 and b * 100 >= a * 105 and losses * 4 >= pairs * 3
    if flag and github:
        print(f"::warning title=Possible performance regression::{name} {delta} "
              f"({a} to {b} ns/op, slower in {losses}/{pairs} pairs)", file=sys.stderr)
    status = "REVIEW" if flag else "—"
    return f"{name}\t{a}\t{b}\t{delta}\t{wins}/{pairs}\t{losses}/{pairs}\t{status}"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--pairs", type=int, default=51)
    parser.add_argument("--github", action="store_true", help="emit GitHub Actions warnings")
    args = parser.parse_args()
    if args.pairs < 1:
        parser.error("--pairs must be positive")
    print("workload\tbefore ns/op\tafter ns/op\tchange\tfaster pairs\tslower pairs\tstatus")
    for suite in ("api", "reports", "borrowed"):
        rows = paired(args.before, args.after, args.pairs, CASES[suite])
        for name, (old, new) in rows.items():
            print(summary(f"{suite}/{name}", old, new, args.github))


if __name__ == "__main__":
    main()

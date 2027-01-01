"""Compare two prebuilt public decoder suites on the same host, alternating run order."""
import argparse
from pathlib import Path
from statistics import median
import subprocess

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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--pairs", type=int, default=51)
    args = parser.parse_args()
    if args.pairs < 1:
        parser.error("--pairs must be positive")
    print("workload\tbefore ns/op\tafter ns/op\tchange\tfaster pairs")
    for suite in ("api", "reports", "borrowed"):
        rows = paired(args.before, args.after, args.pairs, CASES[suite])
        for name, (old, new) in rows.items():
            a, b = median(old), median(new)
            wins = sum(y < x for x, y in zip(old, new))
            print(f"{suite}/{name}\t{a}\t{b}\t{(b / a - 1) * 100:+.1f}%\t{wins}/{args.pairs}")


if __name__ == "__main__":
    main()

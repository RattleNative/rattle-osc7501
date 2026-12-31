"""Summarize prebuilt native workloads. Timings are observations on this runner."""
import argparse
import json
from pathlib import Path
from statistics import median
import subprocess

BIN = Path("bazel-bin/bench")
SAMPLES = 7
# (binary, arguments, expected per-operation checksums)
CASES = {
    "api": ("bench", ["100000"], {"encode": 73, "decode": 40, "scan": 3, "evict": 256}),
    "reports": ("bench", ["10000", "--decode"], {"short": 1, "repeated": 100, "long": 1921}),
    "borrowed": ("borrowed/borrowed", ["100000"], {"decode": 40, "decode_ref": 40}),
    "experimental": ("simd/simd", ["10000"], {"scalar": None, "vector": None}),
}


def parse(output, rounds, expected):
    header, *rows = output.splitlines()
    if header != "workload\toperations\tns/op\tchecksum":
        raise ValueError(header)
    times = {}
    checksums = {}
    for row in rows:
        name, count, ns, checksum = row.split("\t")
        if name in times or name not in expected or int(count) != rounds or int(ns) <= 0:
            raise ValueError(row)
        unit = expected[name]
        if int(checksum) <= 0 or (unit is not None and int(checksum) != rounds * unit):
            raise ValueError(row)
        times[name] = int(ns)
        checksums[name] = int(checksum)
    if times.keys() != expected.keys():
        raise ValueError("missing workload")
    if "vector" in checksums and checksums["scalar"] != checksums["vector"]:
        raise ValueError("SIMD checksum mismatch")
    return times, checksums


def change(current, previous):
    if not previous or any(current[k] != previous.get(k) for k in ("operations", "checksum")):
        return "—"
    base = median(previous["samples"])
    return f"{(median(current['samples']) / base - 1) * 100:+.1f}%"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin-dir", type=Path, default=BIN)
    parser.add_argument("--save", type=Path)
    parser.add_argument("--baseline", type=Path)
    args_cli = parser.parse_args()
    baseline = json.loads(args_cli.baseline.read_text()) if args_cli.baseline else {}
    report = {"commit": subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
              "workloads": {}}
    print(f"### Native benchmarks ({SAMPLES} samples on this runner)\n")
    if baseline:
        print(f"Time vs `{baseline['commit'][:12]}` on a separate run. Lower is faster. Runner load can vary.\n")
    print("| Suite | Workload | Operations/run | Median ns/op | Min | Max | Checksum | Change |")
    print("|---|---|---:|---:|---:|---:|---:|---:|")
    for suite, (binary, args, expected) in CASES.items():
        samples = []
        previous = None
        for _ in range(SAMPLES):
            output = subprocess.check_output([args_cli.bin_dir / binary, *args], text=True)
            times, sums = parse(output, int(args[0]), expected)
            if previous is not None and sums != previous:
                raise ValueError("checksum changed between samples")
            previous = sums
            samples.append(times)
        for name in expected:
            v = [sample[name] for sample in samples]
            key = f"{suite}/{name}"
            row = {"operations": int(args[0]), "samples": v, "checksum": sums[name]}
            report["workloads"][key] = row
            delta = change(row, baseline.get("workloads", {}).get(key))
            print(f"| {suite} | {name} | {args[0]} | {median(v)} | {min(v)} | {max(v)} | {sums[name]} | {delta} |")
    if args_cli.save:
        args_cli.save.write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()

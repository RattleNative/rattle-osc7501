#!/usr/bin/env bash
# Both suites inherit the same affinity, including inside restricted cpusets.
set -euo pipefail
base=$1
shift
cpu=$(python3 -c 'import os; print(min(os.sched_getaffinity(0)))')
echo "Baseline $base"
echo "Candidate $(git rev-parse HEAD)"
echo "Logical CPU $cpu"
taskset -c "$cpu" python3 bench/paired.py "$@"

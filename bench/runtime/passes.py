#!/usr/bin/env python3
"""What does each pass of the optimiser bring? Each is switched off in turn, for the programs of this directory.

    bench/runtime/passes.py run DERUST OUT.json PROGRAM,..    calls run.py; Linux: `./quiet bench/runtime/passes.py run ..`
    bench/runtime/passes.py table FILE.json..                 one table of the results of several such portions

    bench/runtime/passes.py cost DERUST FILE.rs..             what each pass costs the compiler, with -j 1

A portion of 3 programs takes some 2 minutes. The layouts come from `-Z layout-seed` (SEED=N in the environment sets the first).
"""
import json
import os
import re
import statistics
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "../../tools"))
import stats  # noqa: E402

PASSES = ["floats", "div", "arrays", "inline", "split", "values", "cse", "jumps", "loops", "modes", "drops"]
LAYOUTS = "8"
ALL = "all"
NOTABLE = 0.02
COST_RUNS = 5


def run(compiler, out, programs):
    variants = [f"{compiler},-O={ALL}"] + [f"{compiler},-O,-C,opt=-{p}={p}" for p in PASSES]
    options = ["-c", "2", "-k", LAYOUTS, "-n", LAYOUTS, "-s", os.environ.get("SEED", "1"), "-b", ALL, "-o", out, "-p", programs]
    return subprocess.run([sys.executable, f"{HERE}/run.py", *options, *variants]).returncode


def load(paths):
    results = {}
    for path in paths:
        with open(path) as f:
            results.update(json.load(f)["runs"])
    return results


def table(paths):
    results = load(paths)
    print(f"{len(results)} programs. Without a pass, cycles and instructions change by (positive: the pass is worth having):")
    for name in PASSES:
        cycles = {p: stats.compare(runs[name]["cyc"], runs[ALL]["cyc"]) for p, runs in results.items()}
        instructions = [stats.compare(runs[name]["ins"], runs[ALL]["ins"]) for runs in results.values()]
        clear = {p: r for p, r in cycles.items() if r.resolved() and abs(r.log) > NOTABLE}
        most = sorted(clear, key=lambda p: -abs(clear[p].log))[:8]
        print(f"{name:8}{str(stats.mean_ratio(list(cycles.values()))):40}{100 * (stats.mean_ratio(instructions).ratio - 1):+6.1f} %   "
              + ", ".join(f"{p} {100 * (clear[p].ratio - 1):+.0f}" for p in most))


def count(command):
    """Instructions and cycles of a command, in user mode."""
    with tempfile.NamedTemporaryFile("r") as counts:
        subprocess.run(["perf", "stat", "-x,", "-e", "instructions:u,cycles:u", "-o", counts.name, *command], check=True)
        text = counts.read()
    return [int(re.search(rf"^(\d+),,{event}", text, re.M)[1]) for event in ("instructions", "cycles")]


def cost(compiler, sources):
    """One binary, thus one layout of the compiler: the instructions are exact, the cycles good to a percent or two."""
    print(f"{'saved without':16}" + "".join(f"{os.path.basename(s):>24}" for s in sources) + "   (instructions, cycles)")
    results = {}
    with tempfile.TemporaryDirectory() as directory:
        for source in sources:
            for _ in range(COST_RUNS):
                for name in [ALL, *PASSES]:
                    off = [] if name == ALL else ["-C", f"opt=-{name}"]
                    command = [compiler, "--edition", "2021", "-j", "1", "-O", *off, source, "-o", f"{directory}/program"]
                    results.setdefault((source, name), []).append(count(command))
    middle = {k: [statistics.median(column) for column in zip(*runs)] for k, runs in results.items()}
    for name in PASSES:
        cells = [[100 * (1 - x / y) for x, y in zip(middle[s, name], middle[s, ALL])] for s in sources]
        print(f"{name:16}" + "".join(f"{i:+14.1f} %{c:+6.1f} %" for i, c in cells))


def main():
    arguments = sys.argv[1:]
    if len(arguments) == 4 and arguments[0] == "run":
        sys.exit(run(*arguments[1:]))
    if len(arguments) >= 2 and arguments[0] == "table":
        table(arguments[1:])
    elif len(arguments) >= 3 and arguments[0] == "cost":
        cost(arguments[1], arguments[2:])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()

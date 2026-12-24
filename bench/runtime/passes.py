#!/usr/bin/env python3
"""What does each pass of the optimiser bring? Each is switched off in turn.

    bench/runtime/passes.py run COMPILER OUT.json [-m MINUTES] [-s FIRST_SEED] [PASS..]
    bench/runtime/passes.py table OUT.json

`run` builds every program of this directory with -O, and with -O less one pass, each with SEEDS seeds of `-Z layout-seed`,
and counts the cycles of one run of each. It ends after MINUTES (default 5) and goes on from OUT.json when it is called again,
so that others get their turn on the machine. Call it as `quiet taskset -c 2 bench/runtime/passes.py run ..`; needs Linux's perf.

`table` prints how many more cycles there are without each pass, with the 95 % interval over the seeds.
"""
import argparse
import glob
import json
import math
import os
import re
import statistics
import subprocess
import sys
import tempfile
import time

SEEDS = 8
PASSES = ["floats", "div", "arrays", "inline", "split", "values", "cse", "jumps", "loops", "modes", "drops"]
HERE = os.path.dirname(os.path.abspath(__file__))
ALL_ON = "all on"


def programs():
    return sorted(os.path.basename(f)[:-3] for f in glob.glob(os.path.join(HERE, "*.rs")))


def build(compiler, program, off, seed, output):
    command = [compiler, "--edition", "2021", "-O", "-Z", f"layout-seed={seed}", f"{HERE}/{program}.rs", "-o", output]
    if off != ALL_ON:
        command += ["-C", f"opt=-{off}"]
    subprocess.run(command, check=True)


def count(program):
    """Cycles, instructions and output of one run, in user mode."""
    with tempfile.NamedTemporaryFile("r") as counts:
        command = ["perf", "stat", "-x,", "-e", "cycles:u,instructions:u", "-o", counts.name, program]
        output = subprocess.run(command, check=True, stdout=subprocess.PIPE).stdout.decode()
        text = counts.read()
    cycles, instructions = (int(re.search(rf"^(\d+),,{event}", text, re.M)[1]) for event in ("cycles", "instructions"))
    return cycles, instructions, output


def load(path):
    if not os.path.exists(path):
        return {}
    with open(path) as f:
        return json.load(f)


def save(path, results):
    with open(path + ".new", "w") as f:
        json.dump(results, f)
    os.replace(path + ".new", path)


def run(options):
    results, end = load(options.out), time.monotonic() + 60 * options.minutes
    seeds = range(options.first_seed, options.first_seed + SEEDS)
    # All variants of a program with one seed are next to each other in time.
    cases = [(p, s, o) for s in seeds for p in programs() for o in [ALL_ON, *options.passes]]
    cases = [c for c in cases if "/".join(map(str, c)) not in results]
    with tempfile.TemporaryDirectory() as directory:
        output = os.path.join(directory, "program")
        for done, (program, seed, off) in enumerate(cases):
            if time.monotonic() > end:
                break
            build(options.compiler, program, off, seed, output)
            results[f"{program}/{seed}/{off}"] = count(output)
        else:
            done = len(cases)
    save(options.out, results)
    print(f"{done} runs, {len(cases) - done} left")


def relative(results, program, off):
    """Cycles without a pass relative to all on, the variance of that, and the same ratio for instructions."""
    sides = []
    for variant in (ALL_ON, off):
        runs = [v for k, v in results.items() if k.split("/")[0] == program and k.split("/")[2] == variant]
        sides.append(runs)
    if min(map(len, sides)) < 2:
        return None
    if len({r[2] for side in sides for r in side}) != 1:
        sys.exit(f"{program} without {off}: the output is not the same")
    means = [statistics.mean(r[0] for r in side) for side in sides]
    variance = sum(statistics.variance([r[0] / m for r in side]) / len(side) for side, m in zip(sides, means))
    instructions = [statistics.mean(r[1] for r in side) for side in sides]
    return means[1] / means[0], variance, instructions[1] / instructions[0]


def table(path):
    results = load(path)
    print(f"{'without':10}{'cycles':>8}{'+-':>6}{'instr.':>8}   programs that change by more than 3 %, if their own interval is clear of 0")
    for off in [p for p in PASSES if any(k.endswith("/" + p) for k in results)]:
        ratios = {p: relative(results, p, off) for p in programs()}
        ratios = {p: r for p, r in ratios.items() if r}
        if not ratios:
            continue
        mean = math.exp(statistics.mean(math.log(r[0]) for r in ratios.values()))
        half = 1.96 * math.sqrt(sum(r[1] for r in ratios.values())) / len(ratios)
        instructions = math.exp(statistics.mean(math.log(r[2]) for r in ratios.values()))
        clear = {p: r for p, r in ratios.items() if abs(r[0] - 1) > max(0.03, 2.2 * math.sqrt(r[1]))}
        most = sorted(clear, key=lambda p: -abs(math.log(clear[p][0])))[:8]
        names = ", ".join(f"{p} {100 * (clear[p][0] - 1):+.0f}" for p in most)
        print(f"{off:10}{100 * (mean - 1):+7.1f}%{100 * half:6.1f}{100 * (instructions - 1):+7.1f}%   {names}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    runs = commands.add_parser("run")
    runs.add_argument("compiler", type=os.path.abspath)
    runs.add_argument("out")
    runs.add_argument("-m", dest="minutes", type=float, default=5)
    runs.add_argument("-s", dest="first_seed", type=int, default=1)
    runs.add_argument("passes", nargs="*", default=PASSES)
    commands.add_parser("table").add_argument("out")
    options = parser.parse_args()
    if options.command == "run":
        run(options)
    else:
        table(options.out)


if __name__ == "__main__":
    main()

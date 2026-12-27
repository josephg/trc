#!/usr/bin/env python3
"""tests/program_cost.py COMPILER [--write] : how many instructions the programs in bench/runtime need with -O, against tests/program_cost.txt.

A change of the optimiser that makes programs slower has to say so. The count does not depend on what else the machine does: from run to run it
differs by a millionth. It is not time: whoever wants to know that takes bench/runtime/run.py on a quiet machine. Fails if a program needs far more
than in the file, or all together a little more. If that is meant to be, or if they need less, `--write` makes the file anew. x86-64 Linux with `perf`."""
import concurrent.futures
import glob
import math
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
KNOWN = f"{HERE}/program_cost.txt"
ONE = 1.03  # a single program may need so many times what it did
ALL = 1.005  # the geometric mean of all
JOBS = 6


def count(compiler, source, folder):
    """Millions of instructions."""
    program = f"{folder}/{os.path.basename(source)[:-3]}"
    subprocess.run([compiler, "-O", "--edition", "2021", source, "-o", program], check=True, capture_output=True)
    # The programs write to stderr, too.
    subprocess.run(["perf", "stat", "-x", ",", "-o", f"{program}.count", "-e", "instructions:u", program], check=True, capture_output=True, timeout=120)
    with open(f"{program}.count") as f:
        return int(re.search(r"^(\d+),\w*,instructions", f.read(), re.M)[1]) / 1e6


def main():
    compiler = os.path.abspath(sys.argv[1])
    can = platform.machine() == "x86_64" and shutil.which("perf") and subprocess.run(["perf", "stat", "-e", "instructions:u", "true"], capture_output=True).returncode == 0
    if not can:
        return print("program_cost.py: only on x86-64 Linux with perf")
    sources = sorted(glob.glob(f"{HERE}/../bench/runtime/**/*.rs", recursive=True))
    if not sources:
        sys.exit("program_cost.py: no programs in bench/runtime")
    with tempfile.TemporaryDirectory() as folder, concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        counts = pool.map(lambda s: count(compiler, s, folder), sources)
        found = {os.path.basename(s)[:-3]: n for s, n in zip(sources, counts)}
    if "--write" in sys.argv:
        with open(KNOWN, "w") as f:
            f.writelines(f"{name} {n:.1f}\n" for name, n in found.items())
        return print(f"program_cost.py: {len(found)} programs written")
    with open(KNOWN) as f:
        known = {name: float(n) for name, n in map(str.split, f)}
    if known.keys() != found.keys():
        sys.exit(f"program_cost.py: not the programs of the file: {sorted(known.keys() ^ found.keys())}")
    ratios = {name: found[name] / known[name] for name in found}
    mean = math.exp(sum(map(math.log, ratios.values())) / len(ratios))
    bad = [name for name in ratios if ratios[name] > ONE]
    for name in sorted(ratios, key=ratios.get, reverse=True):
        if abs(ratios[name] - 1) > 0.01:
            print(f"{'MORE' if name in bad else 'other'}: {name} {found[name]:.0f} M instructions, {ratios[name]:.3f} times what it was")
    print(f"program_cost.py: {len(ratios)} programs, {mean:.4f} times the instructions, {'BAD' if bad or mean > ALL else 'ok'}")
    sys.exit(bool(bad) or mean > ALL)


if __name__ == "__main__":
    main()

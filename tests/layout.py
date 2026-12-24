#!/usr/bin/env python3
"""tests/layout.py COMPILER [OPTION..] : programs made with `-Z layout-seed` do what they do without it.

For each program, with and without -O: with two seeds it prints the same and ends the same way, the bytes
are others for each seed, and for one seed they are always the same. The programs unwind, print where they panic, show
backtraces and take addresses of fns, as these lean on tables of where code is. What does not compile is left out.
"""
import concurrent.futures
import glob
import itertools
import os
import re
import subprocess
import sys
import tempfile
os.environ['RUSTC_BOOTSTRAP'] = '1'  # for features and `-Z`

HERE = os.path.dirname(os.path.abspath(__file__))
PROGRAMS = ["unwind/*.rs", "realstd/*.rs", "run_opt/*.rs"]
MODES = [[], ["-O"]]
SEEDS = [1, 2]
ADDRESS = re.compile(rb"0x[0-9a-f]+")


def build(compiler, options, source, output):
    command = [compiler, "--edition", "2021", *options, source, "-o", output]
    return subprocess.run(command, capture_output=True, text=True).returncode == 0


def result(program):
    """What a program prints and how it ends."""
    try:
        environment = dict(os.environ, RUST_BACKTRACE="1")
        r = subprocess.run([program], capture_output=True, timeout=10, stdin=subprocess.DEVNULL, env=environment)
    except subprocess.TimeoutExpired:
        return "too long"
    return r.stdout, ADDRESS.sub(b"ADDRESS", r.stderr), r.returncode


def content(path):
    with open(path, "rb") as f:
        return f.read()


def problem(compiler, options, source, directory):
    """What is wrong with the seeded programs of one source: "" if nothing is, None if the source is of no use here."""
    program = os.path.join(directory, "program")
    if not build(compiler, options, source, program):
        return None
    plain, expected = content(program), result(program)
    if expected == "too long" or result(program) != expected:
        return None  # it waits for something, or prints something else each time
    seen = [plain]
    for seed in SEEDS:
        seeded = [*options, "-Z", f"layout-seed={seed}"]
        if not build(compiler, seeded, source, program):
            return f"does not compile with seed {seed}"
        seen.append(content(program))
        if result(program) != expected:
            return f"does something else with seed {seed}"
        if not build(compiler, [*seeded, "-j", "1"], source, program) or content(program) != seen[-1]:
            return f"other bytes with -j 1 and seed {seed}"
    return "" if len(set(seen)) == len(seen) else "a seed changes nothing"


def main():
    compiler, options = os.path.abspath(sys.argv[1]), sys.argv[2:]
    sources = [f for p in PROGRAMS for f in sorted(glob.glob(os.path.join(HERE, p)))]

    def check(case):
        source, mode = case
        with tempfile.TemporaryDirectory() as directory:
            return source, mode, problem(compiler, [*options, *mode], source, directory)

    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        answers = list(pool.map(check, itertools.product(sources, MODES)))
    bad = [a for a in answers if a[2]]
    for source, mode, wrong in bad:
        print(f"FAIL {os.path.relpath(source, HERE)} {' '.join(mode)}: {wrong}")
    good = sum(a[2] == "" for a in answers)
    print(f"layout: {good} ok, {len(bad)} bad, {len(answers) - good - len(bad)} left out")
    return bool(bad) or good == 0


if __name__ == "__main__":
    sys.exit(main())

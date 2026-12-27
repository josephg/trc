#!/usr/bin/env python3
"""tests/compile_cost.py COMPILER [--write] : how many instructions the compiler itself needs, against tests/compile_cost.txt.

Many small steps of half a percent each made derust slower, and none was refused. So a landing may not need more than the file says,
all programs together: programs of target/bench and crates of others as cargo compiles them, with one thread. The count does not depend
on what else the machine does. It does depend on how the compiler was built: the file holds the counts of the build of tools/quick.py
(profile iter), and says nothing of others. Whoever has to cost more takes `--write` into the same commit and says why there; whoever
saves writes the file too, so that it is not lost again. The first column never changes: the main of the day when this began.
x86-64 Linux with `perf`."""
import math
import os
import platform
import re
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, f"{HERE}/../tools")
import realcost  # noqa: E402

KNOWN = f"{HERE}/compile_cost.txt"
PROGRAMS = ["r100", "n100", "k100"]
ONE = 1.01  # a single one may need so many times what it did
ALL = 1.002  # the geometric mean of all


def count(words, **options):
    """Millions of instructions, the least of three runs."""
    counts = []
    for _ in range(3):
        done = subprocess.run(["perf", "stat", "-x,", "-e", "instructions:u", *words], capture_output=True, text=True, errors="replace", timeout=120, **options)
        if done.returncode != 0:
            sys.exit(f"compile_cost.py: {done.stderr[-1000:]}")
        counts.append(int(re.search(r"^(\d+),\w*,instructions", done.stderr, re.M)[1]) / 1e6)
    return min(counts)


def measure(compiler):
    """{name: millions of instructions}"""
    out = os.path.abspath("target/compile_cost.out")
    found = {name: count([compiler, "--edition", "2021", f"target/bench/{name}.rs", "-j", "1", "-o", out]) for name in PROGRAMS}
    os.remove(out)
    shutil.copytree("tests/bigtree", f"{realcost.HERE}/bigtree", dirs_exist_ok=True)
    realcost.CARGO_HOME = os.environ.get("CARGO_HOME", realcost.CARGO_HOME)
    for crate, (words, variables) in zip(realcost.CRATES, realcost.calls(compiler, f"cost{os.getpid()}")):
        found[crate] = count([*words, "-j", "1"], env=variables, cwd=variables["CARGO_MANIFEST_DIR"])
    shutil.rmtree(f"{realcost.HERE}/cost{os.getpid()}", ignore_errors=True)
    return found


def read():
    """{name: (at the beginning, what a landing may need)}"""
    with open(KNOWN) as f:
        return {name: (float(first), float(last)) for name, first, last in (line.split() for line in f if not line.startswith("#"))}


def write(found):
    first = {name: n[0] for name, n in read().items()} if os.path.exists(KNOWN) else {}
    with open(KNOWN, "w") as f:
        f.write("# program, millions of instructions at the beginning (27 December 2026), and what a landing may need: tests/compile_cost.py\n")
        f.writelines(f"{name} {first.get(name, n):.1f} {n:.1f}\n" for name, n in found.items())


def mean(ratios):
    return math.exp(sum(map(math.log, ratios)) / len(ratios))


def main():
    if platform.machine() != "x86_64" or not shutil.which("perf") or subprocess.run(["perf", "stat", "-e", "instructions:u", "true"], capture_output=True).returncode:
        return print("compile_cost.py: only on x86-64 Linux with perf")
    found = measure(os.path.abspath(sys.argv[1]))
    if "--write" in sys.argv:
        write(found)
    known = read()
    bad = False
    for name, now in found.items():
        first, last = known[name]
        bad |= now > ONE * last
        print(f"{name} {now:.1f} M instructions, {now / last - 1:+.2%} against the last landing that wrote the file, {now / first - 1:+.2%} since the beginning")
    step, whole = (mean([now / known[name][i] for name, now in found.items()]) for i in (1, 0))
    bad |= step > ALL
    print(f"compile_cost.py: {step - 1:+.2%} for all, {whole - 1:+.2%} since the beginning, {'BAD' if bad else 'ok'}")
    sys.exit(bad)


if __name__ == "__main__":
    main()

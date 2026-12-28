#!/usr/bin/env python3
"""tests/compile_cost.py COMPILER [--write] : how many instructions the compiler itself needs, against tests/compile_cost.txt.

Many small steps of half a percent each made derust slower, and none was refused. So a landing may not need more than the file says,
all programs together: two generated crates of about a hundred files with 1000 lines each (tools/manyfiles.py), and crates of others as cargo
compiles them, with one thread. The count does not depend
on what else the machine does, but on how the compiler was built. COMPILER is the build of tools/quick.py (profile iter), which is there
in a minute, but does not optimise across all files: small fns in new places look dear in it. So if it needs more than the file says, the
release build is taken from tools/built.py, or made, 4 to 9 minutes, and only that decides. Whoever has to cost more takes `--write` into the same commit and says why
there; whoever saves writes the file too, so that it is not lost again. The columns of the beginning never change: batch 125.
While the borrow checker is written anew the counts are without it: it has a yardstick of its own, what it needed alone in batch 125 (release
builds: tokio 272, serde_core 309, syn 232).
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
import manyfiles  # noqa: E402
import realcost  # noqa: E402

# Said in the measured call alone, as when the file was written: libraries and images are made as people have them.
os.environ.pop("DERUST_BORROWCK", None)
# quick.py sets it for every step: its self-checks cost 0.7 to 2.2 %, and nobody who compiles has them.
os.environ.pop("DERUST_STRICT", None)
WITHOUT = ["-C", "borrowck=no"]

KNOWN = f"{HERE}/compile_cost.txt"
ONE = 1.01  # a single one may need so many times what it did
ALL = 1.002  # the geometric mean of all


def count(words, **options):
    """Millions of instructions, the least of three runs."""
    counts = []
    for _ in range(3):
        done = subprocess.run(["perf", "stat", "-x,", "-e", "instructions:u", *words, *WITHOUT], capture_output=True, text=True, errors="replace", timeout=120, **options)
        if done.returncode != 0:
            sys.exit(f"compile_cost.py: {done.stderr[-1000:]}")
        counts.append(int(re.search(r"^(\d+),\w*,instructions", done.stderr, re.M)[1]) / 1e6)
    return min(counts)


def measure(compiler):
    """{name: millions of instructions}"""
    out = os.path.abspath("target/compile_cost.out")
    found = {name: count([compiler, "--edition", "2021", manyfiles.tree(name), "-j", "1", "-o", out]) for name in manyfiles.SMALL}
    os.remove(out)
    shutil.copytree("tests/bigtree", f"{realcost.HERE}/bigtree", dirs_exist_ok=True)
    realcost.CARGO_HOME = os.environ.get("CARGO_HOME", realcost.CARGO_HOME)
    for crate, (words, variables) in zip(realcost.CRATES, realcost.calls(compiler, f"cost{os.getpid()}")):
        found[crate] = count([*words, "-j", "1"], env=variables, cwd=variables["CARGO_MANIFEST_DIR"])
    shutil.rmtree(f"{realcost.HERE}/cost{os.getpid()}", ignore_errors=True)
    return found


def read():
    """{program: {build: (at the beginning, what a landing may need)}}"""
    with open(KNOWN) as f:
        rows = [line.split() for line in f if not line.startswith("#")]
    return {name: {"iter": (float(a), float(b)), "release": (float(c), float(d))} for name, a, b, c, d in rows}


def write(build, found):
    known = read()
    for name, n in found.items():
        known[name][build] = (known[name][build][0], n)
    with open(KNOWN) as f:
        head = f.readline()
    with open(KNOWN, "w") as f:
        f.write(head)
        f.writelines(f"{name} {' '.join(f'{n:.1f}' for build in ('iter', 'release') for n in row[build])}\n" for name, row in known.items())


def mean(ratios):
    return math.exp(sum(map(math.log, ratios)) / len(ratios))


def is_dear(build, found):
    """Does this build need more than the last landing that wrote the file?"""
    known = {name: row[build] for name, row in read().items()}
    for name, now in found.items():
        first, last = known[name]
        print(f"{build}: {name} {now:.1f} M instructions, {now / last - 1:+.2%} against the file, {now / first - 1:+.2%} since the beginning")
    step, whole = (mean([now / known[name][i] for name, now in found.items()]) for i in (1, 0))
    dear = step > ALL or any(now > ONE * known[name][1] for name, now in found.items())
    print(f"compile_cost.py, {build}: {step - 1:+.2%} for all, {whole - 1:+.2%} since the beginning, {'DEAR' if dear else 'ok'}")
    return dear


def release():
    """The compiler of these sources as it is given to people. If they are those of a commit, as quick.py says, there is one for all."""
    commit = os.environ.get("DERUST_COMMIT")
    if commit:
        done = subprocess.run([sys.executable, "tools/built.py", commit, "--here", "--inside", "--profile", "release", "--from", "."], stdout=subprocess.PIPE, text=True)
        if done.returncode != 0:
            sys.exit(f"{done.stdout[-3000:]}\ncompile_cost.py: no release build")
        return done.stdout.split()[-1]
    subprocess.run(["cargo", "build", "--release", "--locked", "--target-dir", "target/compile_cost"], cwd="core", check=True, capture_output=True, timeout=800)
    return os.path.abspath("core/target/compile_cost/release/derust")


def main():
    if platform.machine() != "x86_64" or not shutil.which("perf") or subprocess.run(["perf", "stat", "-e", "instructions:u", "true"], capture_output=True).returncode:
        return print("NOT RUN: compile_cost: only on x86-64 Linux with perf")
    found = measure(os.path.abspath(sys.argv[1]))
    if "--write" in sys.argv:
        write("iter", found)
        return write("release", measure(release()))
    sys.exit(is_dear("iter", found) and is_dear("release", measure(release())))


if __name__ == "__main__":
    main()

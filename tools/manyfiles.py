#!/usr/bin/env python3
"""tools/manyfiles.py [-n RUNS] [--large] [--borrowck] COMPILER..: how long crates of many files take.

Nobody writes files of 100,000 lines: what counts is a crate of hundreds or thousands of files with about 1000 lines each. These are
generated programs of bench/inputs, cut into files by tools/cutfile.py: SMALL has some 200 files in two crates, for each landing; LARGE
two crates of some 1000 files. A few modules cannot be cut and stay longer. Each comes from `r..`, traits and generics at the rates of
real Rust, and `n..`, which uses the library a lot.

For each compiler: wall time with 8 threads, the compilers by turns and in random order, and instructions with one thread. The borrow
checker is off unless --borrowck is given. The layout of the code alone moves times by up to 5 %, instructions by next to nothing.
Runs in the folder with target/; the programs are made there once, in target/bench/files. Other tools import `tree`, SMALL and LARGE."""
import argparse
import os
import random
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
FILES = "target/bench/files"
SMALL = ["r100f", "n100l"]
LARGE = ["r1m", "n1ml"]
LEAST = 500  # a module with fewer lines stays in the file around it: then the middle file has about 1000
PAUSE = 0.03  # s before each run: with all cores busy the clock falls, and who starts at once pays for the run before (docs/EXPERIMENTS.md, "The clock")


def source(name):
    """The program in one file: that of target/bench, or unpacked from bench/inputs."""
    path = f"target/bench/{name}.rs"
    if not os.path.exists(path):
        packed = f"bench/inputs/{name}.rs.xz"
        if not os.path.exists(packed):
            sys.exit(f"manyfiles.py: neither {path} nor {packed} is there, see bench/inputs/README.md")
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(f"{path}.{os.getpid()}", "wb") as f:
            subprocess.run(["xz", "-dc", packed], stdout=f, check=True)
        os.rename(f"{path}.{os.getpid()}", path)
    return path


def tree(name):
    """The first file of program `name` in many files, which are made if they are not there."""
    folder = os.path.abspath(f"{FILES}/{name}-{LEAST}")
    if not os.path.exists(folder):
        os.makedirs(os.path.dirname(folder), exist_ok=True)
        made = tempfile.mkdtemp(dir=os.path.dirname(folder))
        subprocess.run([sys.executable, f"{HERE}/cutfile.py", source(name), f"{made}/tree", str(LEAST)], stdout=subprocess.DEVNULL, check=True)
        try:
            os.rename(f"{made}/tree", folder)
        except OSError:  # somebody else was faster
            if not os.path.exists(folder):
                raise
        shutil.rmtree(made)
    return f"{folder}/main.rs"


def compile_tree(compiler, name, out, options, before=()):
    """Milliseconds, and what was said."""
    start = time.perf_counter()
    done = subprocess.run([*before, compiler, "--edition", "2021", tree(name), "-o", out, *options], capture_output=True, text=True, errors="replace", timeout=300)
    ms = 1000 * (time.perf_counter() - start)
    if done.returncode != 0:
        sys.exit(f"manyfiles.py: {compiler} does not compile {name}:\n{done.stderr[-1000:]}")
    return ms, done.stderr


def instructions(compiler, name, out, options=()):
    """Millions of instructions with one thread, the least of three runs."""
    counts = [compile_tree(compiler, name, out, ["-j1", *options], ["perf", "stat", "-x,", "-e", "instructions:u"])[1] for _ in range(3)]
    return min(int(re.search(r"^(\d+),\w*,instructions", x, re.M)[1]) / 1e6 for x in counts)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("-n", type=int, default=15, help="runs of each compiler")
    parser.add_argument("--large", action="store_true", help="the crates of a thousand files as well")
    parser.add_argument("--borrowck", action="store_true", help="with the borrow checker")
    parser.add_argument("compilers", nargs="+")
    args = parser.parse_args()
    compilers = [os.path.abspath(x) for x in args.compilers]
    options = ["-C", f"borrowck={'yes' if args.borrowck else 'no'}"]
    with tempfile.TemporaryDirectory(dir="target") as folder:
        out = f"{folder}/out"
        for name in SMALL + (LARGE if args.large else []):
            files = sum(len(x[2]) for x in os.walk(os.path.dirname(tree(name))))
            print(f"{name}, {files} files")
            for compiler in compilers:  # a new one makes the image of the library first
                compile_tree(compiler, name, out, options)
            times = [[] for _ in compilers]
            for _ in range(args.n):
                for i in random.sample(range(len(compilers)), len(compilers)):
                    time.sleep(PAUSE)
                    times[i].append(compile_tree(compilers[i], name, out, ["-j8", *options])[0])
            counts = [instructions(x, name, out, options) for x in compilers] if shutil.which("perf") else [None for _ in compilers]
            for compiler, ms, count in zip(compilers, times, counts):
                middle, first = statistics.median(ms), statistics.median(times[0])
                line = f"  -j8 {middle:8.1f} ms {100 * middle / first - 100:+5.1f} %, least {min(ms):.1f}"
                if count:
                    line += f"   -j1 {count:9.1f} M instructions {100 * count / counts[0] - 100:+6.2f} %"
                print(f"{line}   {os.path.relpath(compiler)}", flush=True)


if __name__ == "__main__":
    main()

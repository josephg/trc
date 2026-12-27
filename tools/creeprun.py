#!/usr/bin/env python3
"""tools/creeprun.py BASE NEW RUNS: what two compilers need, in milliseconds and instructions. The part of tools/creep.py that runs on
the machine for timings, in ~/src/derust and alone. A last line `RESULT ..` has the numbers for the table."""
import glob
import json
import os
import random
import re
import shutil
import subprocess
import sys
import tempfile
import time

import manyfiles
import realcost

PAUSE = 0.03  # s. With all cores busy the processor lowers its clock, and what starts at once pays for the run before
MOST = 1.05  # more instructions than that times those of BASE are too many
UNSURE = 0.05  # two layouts of the same code differ by up to that in time
PROGRAMS = ["empty", *manyfiles.SMALL, *manyfiles.LARGE]
FEWER_RUNS = dict.fromkeys(manyfiles.LARGE, 3)  # a third of the runs
# Threads make the image of the library, so its tables are in another order each time. What an empty program needs differs by up to 5 % between
# two images of the same compiler, hence it is measured with several. The least of four is good to 1 %.
IMAGES = 4
WHOLE = ["ripgrep-16.0.0", "just-1.60.0"]
WHOLE_RUNS = 3
CORES = {1: "2", 8: "0-7"}


def change(new, old):
    return f"{100 * new / old - 100:+.1f}%"


def timed(new, old):
    """The change of a time, with a `~` if the layout of the code alone could make it."""
    return ("~" if abs(new / old - 1) < UNSURE else "") + change(new, old)


def counted(command, **options):
    """Runs it. Its output, millions of instructions, those of its children included, and milliseconds."""
    started = time.perf_counter()
    done = subprocess.run(["perf", "stat", "-x,", "-e", "instructions:u", *command], capture_output=True, text=True, errors="replace", timeout=300, **options)
    seconds = time.perf_counter() - started
    if done.returncode != 0:
        sys.exit(f"{' '.join(command)[:200]}:\n{done.stderr[-1500:]}")
    return done.stderr, int(re.findall(r"^(\d+),\w*,instructions", done.stderr, re.M)[-1]) / 1e6, 1000 * seconds


class Report:
    """Prints a line for each measurement, and keeps the numbers of the new compiler."""

    def __init__(self):
        self.row = {}

    def times(self, name, old, new):
        print(f"{name:24}{old:11.2f}{new:11.2f}  ms{timed(new, old):>10}")
        self.row[f"{name} ms"] = new

    def instructions(self, name, old, new, grew=""):
        print(f"{name:24}{old:11.1f}{new:11.1f}  M {change(new, old):>10}{grew}")
        self.row[f"{name} M"] = new
        if new > MOST * old:
            print(f"GREW {name}: {change(new, old)} instructions{grew}")


# ---- one crate, one call of the compiler ----


def with_image(cache):
    """The environment for a compiler that has the image of the library in the folder `cache`, or, if that is `None`, where it always is."""
    return dict(os.environ, DERUST_CACHE=cache) if cache else None


def compile_file(compiler, file, jobs, out, cache):
    """Milliseconds of each phase and in all, as the compiler tells them, and instructions."""
    time.sleep(PAUSE)
    command = ["taskset", "-c", CORES[jobs], compiler, "--edition", "2021", file, "-o", out, "-j", str(jobs), "--time", "-C", "borrowck=no"]
    said, instructions, _ = counted(command, env=with_image(cache))
    phases = {name: float(ms) for name, ms in re.findall(r"(\w+) ([\d.]+)", said.split("| ")[0])}
    phases["total"] = float(re.search(r"total ([\d.]+)", said)[1])
    phases["instructions"] = instructions
    return phases


def least(compilers, file, jobs, runs, out, images):
    """The least of each number for each compiler, of so many runs with each of its images. They take turns, each time in another order."""
    best = [{} for _ in compilers]
    for _ in range(runs):
        turns = [(numbers, compiler, cache) for numbers, compiler, caches in zip(best, compilers, images) for cache in caches]
        random.shuffle(turns)
        for numbers, compiler, cache in turns:
            for name, value in compile_file(compiler, file, jobs, out, cache).items():
                numbers[name] = min(value, numbers.get(name, value))
    return best


def grown_phases(old, new):
    """The phases that take longer than before by more than chance."""
    more = [(new[x] - old.get(x, 0), x) for x in new if x not in ("total", "instructions")]
    return "".join(f"   {x} +{ms:.2f} ms" for ms, x in sorted(more, reverse=True) if ms > max(0.005 * old["total"], 0.02))


def fresh_images(compiler, file, folder, number):
    """Has the compiler make the image of the library anew, `IMAGES` times, by compiling `file`. The folders they are in."""
    caches = [f"{folder}/image-{number}-{i}" for i in range(IMAGES)]
    for cache in caches:
        os.mkdir(cache)
        done = subprocess.run([compiler, file, "-o", f"{folder}/out"], env=with_image(cache), capture_output=True, text=True, errors="replace")
        if done.returncode != 0:
            sys.exit(f"creeprun.py: an image of the library was not made\n{done.stderr[-1500:]}")
    return caches


def files(compilers, runs, report):
    with tempfile.TemporaryDirectory(dir="target/tmp") as folder:
        empty = f"{folder}/empty.rs"
        with open(empty, "w") as f:
            f.write("fn main() {}\n")
        # A compiler that is new here first makes the image of the library, once, and says so.
        for compiler in compilers:
            subprocess.run([compiler, empty, "-o", f"{folder}/out"], check=True)
        for name in PROGRAMS:
            if name == "empty":
                images = [fresh_images(compiler, empty, folder, i) for i, compiler in enumerate(compilers)]
                path, times = empty, max(3, runs // IMAGES)
            else:
                images = [[None] for _ in compilers]
                path, times = manyfiles.tree(name), max(3, runs // FEWER_RUNS.get(name, 1))
            for jobs in CORES:
                old, new = least(compilers, path, jobs, times, f"{folder}/out", images)
                report.times(f"{name} -j{jobs}", old["total"], new["total"])
                if jobs == 1:
                    report.instructions(name, old["instructions"], new["instructions"], grown_phases(old, new))
            # They are 200 MB each, and target/tmp may be in memory.
            for cache in (x for caches in images for x in caches if x):
                shutil.rmtree(cache)


# ---- whole programs with cargo ----

CARGO = f"{realcost.HERE}/cargo"  # tools/creep.py puts their crates there


def unpack(program):
    """The sources of a program, with the versions of crates that tests/creep has for it."""
    folder = f"{realcost.HERE}/{program}"
    shutil.rmtree(folder, ignore_errors=True)
    os.makedirs(folder)
    archive = glob.glob(f"{CARGO}/registry/cache/*/{program}.crate")[0]
    subprocess.run(["tar", "xzf", archive, "-C", folder, "--strip-components", "1"], check=True)
    for name in glob.glob(f"{folder}/rust-toolchain*"):
        os.remove(name)
    shutil.copy(f"{realcost.HERE}/creep/{program}.lock", f"{folder}/Cargo.lock")
    return folder


def build(compiler, folder):
    """Instructions and milliseconds of a build from nothing, cargo and build scripts included."""
    built = f"{realcost.HERE}/whole"
    shutil.rmtree(built, ignore_errors=True)
    time.sleep(PAUSE)
    _, instructions, ms = counted(["cargo", "build", "--offline", "--locked", "--target-dir", built], cwd=folder, env=dict(realcost.environment(compiler), CARGO_HOME=CARGO))
    shutil.rmtree(built)
    return instructions, ms


def whole_programs(compilers, report):
    for program in WHOLE:
        folder = unpack(program)
        rounds = [[build(compiler, folder) for compiler in compilers] for _ in range(WHOLE_RUNS)]
        (old, old_ms), (new, new_ms) = ([min(x) for x in zip(*runs)] for runs in zip(*rounds))
        name = program.rpartition("-")[0]
        report.times(name, old_ms, new_ms)
        report.instructions(name, old, new)


def main():
    compilers, runs = [os.path.abspath(x) for x in sys.argv[1:3]], int(sys.argv[3])
    report = Report()
    print(f"{'':24}{'base':>11}{'new':>11}")
    files(compilers, runs, report)
    for crate, old, new in realcost.compare(*compilers):
        report.instructions(crate, old, new)
    whole_programs(compilers, report)
    print("RESULT " + json.dumps(report.row))


if __name__ == "__main__":
    main()

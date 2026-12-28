#!/usr/bin/env python3
"""Tests the solver for questions about traits.

    core/traits/check.py                 its small tests, which need no data: a step of tools/check.py
    core/traits/check.py DATA            the whole comparison with both solvers of rustc, about ten minutes: builds from this
                                         folder, asks everything, compares each table with expected/
    core/traits/check.py DATA --only X   only the runs whose name has X in it
    core/traits/check.py DATA --write    writes what comes out into expected/: only when a difference is understood

On leaf: q test --cores 6 -- core/traits/check.py /scratch/derust/traits/ext

DATA is `ext` of the traits lab: what its driver has written about real crates, small programs and rustc's own tests, with
rustc's answers (designs/traits/lab-tuned, `run.sh` makes it). expected/ holds the tables as the lab had them, the few known
differences from rustc among them, which its NOTES.md explains.

It fails if a table differs, if fewer questions were compared than LEAST says, or if the program was not built from the
sources beside this file.
"""
import argparse
import difflib
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
CORE = os.path.dirname(HERE)
TARGET = os.environ.get("CARGO_TARGET_DIR", f"{CORE}/target")
PROJECTS, PROGRAMS = ["out", "more-out", "third-out"], ["probes", "grown-out", "ui-out"]
SMALL_TESTS = 25  # so many at least
# What must have been compared at least: questions with both solvers, and pairs of impls.
LEAST = {"questions": 4_000_000, "pairs": 100_000}


def runs():
    """The name of each run and its arguments."""
    for folder in PROJECTS:
        yield f"check-{folder}", ["check", folder]
        yield f"bodies-{folder}", ["bodies", folder]
        yield f"habits-{folder}", ["habits", folder]
    for folder in PROGRAMS:
        yield f"check-{folder}", ["check", folder, "--apart"]
    yield "pairs-ui-pairs", ["pairs", "ui-pairs"]


def hash_of_sources():
    """As world/build.rs works it out."""
    files = []
    for folder in ("../src", "src"):
        for where, _, names in os.walk(f"{HERE}/world/{folder}"):
            files += [os.path.join(folder, os.path.relpath(where, f"{HERE}/world/{folder}"), x) for x in names if x.endswith(".rs")]
    value = 0xCBF29CE484222325
    for name in sorted(x.replace("/./", "/") for x in files):
        with open(f"{HERE}/world/{name}", "rb") as f:
            text = name.encode() + b"\0" + f.read() + b"\0"
        for byte in text:
            value = (value ^ byte) * 0x100000001B3 & 0xFFFFFFFFFFFFFFFF
    return f"{value:016x}"


def compared(output):
    """How many questions and pairs a run has compared, by what it says itself."""
    questions = sum(int(x) for x in re.findall(r"^(\d+) questions, each to both rule sets", output, re.M))
    pairs = sum(int(x) for x in re.findall(r"^ +(\d+) (?:with an impl of the crate,|other pairs,) +same", output, re.M))
    return {"questions": questions, "pairs": pairs}


def small_tests():
    command = ["cargo", "test", "-p", "derust-traits", "-p", "derust-traits-world"]
    done = subprocess.run(command, cwd=CORE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    passed = sum(int(x) for x in re.findall(r"^test result: ok\. (\d+) passed", done.stdout, re.M))
    print(f"{passed} small tests of the solver passed")
    if done.returncode != 0:
        print(done.stdout[-5000:])
        return "check.py: small tests fail"
    if passed < SMALL_TESTS:
        return f"check.py: only {passed} small tests, there were {SMALL_TESTS}"
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("data", nargs="?")
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--only", default="")
    args = parser.parse_args()
    if not args.data:
        return small_tests()
    subprocess.run(["cargo", "build", "--release", "-q", "-p", "derust-traits-world"], cwd=CORE, check=True)
    program = f"{TARGET}/release/derust-traits-world"
    built = subprocess.run([program, "hash"], capture_output=True, text=True, check=True).stdout.strip()
    sources = hash_of_sources()
    print(f"sources {sources}, program built from {built}")
    if built != sources:
        return "check.py: the program was built from other sources than those beside this file"

    os.makedirs(f"{HERE}/expected", exist_ok=True)
    total, different = {what: 0 for what in LEAST}, []
    for name, (command, folder, *more) in runs():
        if args.only not in name:
            continue
        done = subprocess.run([program, command, f"{args.data}/{folder}", *more], capture_output=True, text=True)
        path = f"{HERE}/expected/{name}.txt"
        for what, n in compared(done.stdout).items():
            total[what] += n
        if args.write:
            with open(path, "w") as f:
                f.write(done.stdout)
        with open(path) as f:
            wanted = f.read()
        # 1: something does not hold. The tables say what, and expected/ which of it is known.
        same = done.stdout == wanted and done.returncode in (0, 1)
        print(f"{name}: {'as expected' if same else 'DIFFERENT'}, exit code {done.returncode}, {len(wanted.splitlines())} lines", flush=True)
        if not same:
            different.append(name)
            lines = difflib.unified_diff(wanted.splitlines(), done.stdout.splitlines(), "expected", "now", lineterm="", n=0)
            print("\n".join(x[:300] for x in list(lines)[:40]))
            print(done.stderr[-2000:])
    print(f"compared: {total['questions']:,} questions with both solvers of rustc, {total['pairs']:,} pairs of impls")
    if different:
        return f"check.py: other than expected: {', '.join(different)}"
    if not args.only and (few := [what for what, least in LEAST.items() if total[what] < least]):
        return f"check.py: too few {' and '.join(few)} were compared; at least {LEAST}"
    return None


if __name__ == "__main__":
    sys.exit(main())

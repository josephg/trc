#!/usr/bin/env python3
"""Counts crashes of the compiler that it catches and passes over, by the place where they are.

    tools/caught.py COMPILER [-j JOBS] [--only PART] [--rust DIR]   DIR: the tests of rustc, if tools/rusttests.py can't find them

Compiles, each in several ways (with all lints, with -g, with -O, with what the borrow checker goes by printed): `ours`, the programs in tests/run_* and tests/real*;
`crates`, those of tests/realcrates.txt; `ui` and `crashes`, those tests of rustc; `trees`, those of tests/realtrees.txt; `big`, tests/bigtree; and `linked`, tests/crates and tests/crates_err. DERUST_STRICT tells of a
crash, and is given `count:FILE` here, so that the compiler goes on. A crash in something that asks only whether it may do more is
seen nowhere else: a lint says nothing then, or the borrow checker does not check.
"""
import argparse
import collections
import glob
import os
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WAYS = (["--warnings"], ["-g"], ["-O"], ["-C", "borrowck=trail"])
PARTS = ["ours", "crates", "ui", "crashes", "trees", "big", "linked"]
SECONDS = 30
WRAPPER = """#!/bin/bash
export DERUST_STRICT={count}
exec {compiler} "$@" {more}
"""


def compile_all(jobs, sources, count, tmp):
    """`sources`: words of a command, and variables of the environment for each."""
    def one(source):
        number, (command, variables) = source
        ended = []
        for way in WAYS:
            try:
                done = subprocess.run([*command, *way, "-o", f"{tmp}/out{number}"], env={**os.environ, **variables, "DERUST_STRICT": count},
                                      capture_output=True, timeout=SECONDS, cwd=tmp)
                ended.append(done.returncode)
            except subprocess.TimeoutExpired:
                print(f"no end after {SECONDS} s: {' '.join([*command, *way])[:400]}", flush=True)
                ended.append(None)
        if os.path.exists(f"{tmp}/out{number}"):
            os.remove(f"{tmp}/out{number}")
        return ended
    with ThreadPoolExecutor(jobs) as pool:
        ended = [code for codes in pool.map(one, enumerate(sources)) for code in codes]
    print(f"{ended.count(0)} of {len(ended)} compilations succeeded")
    # If most fail, this test has not seen what it is for.
    return ended.count(None) + (ended.count(0) * 2 < len(ended))


def ours(compiler):
    files = sorted(f for f in glob.glob(f"{ROOT}/tests/run_*/*.rs") + glob.glob(f"{ROOT}/tests/real*/*.rs"))
    return [([compiler, "--edition", "2021", f], {}) for f in files]


def crates(compiler):
    import realcrates
    found = []
    for line in open(realcrates.LIST):
        if line[0] == "#":
            continue
        folder = realcrates.where("-".join(line.split()[:2]))
        call = folder and realcrates.setup(folder)
        if call:
            found.append(([compiler, *call[0], call[1]], call[2]))
    return found


def with_tool(compiler, count, tmp, command, more=""):
    """Runs one of our tools with a compiler that counts."""
    wrapper = f"{tmp}/derust"
    with open(wrapper, "w") as f:
        f.write(WRAPPER.format(count=count, compiler=compiler, more=more))
    os.chmod(wrapper, 0o755)
    done = subprocess.run([sys.executable, *(x.format(cc=wrapper) for x in command)], cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
    # With a compiler that goes on after a crash its answer may be another one, but its last line shows whether it did its work.
    print(f"{command[0]}: exit {done.returncode}: {(done.stdout.strip().splitlines() or ['it says nothing'])[-1][:200]}")
    return int(not done.stdout.strip() or "Traceback (most recent call last)" in done.stdout)


def report(file):
    text = open(file).read() if os.path.exists(file) else ""
    places = collections.defaultdict(list)
    for crash, command in re.findall(r"^CRASH (.*)\n    (.*)$", text, re.M):
        places[re.sub(r"^panicked at ", "", crash)[:200]].append(command)
    for place, commands in sorted(places.items(), key=lambda x: -len(x[1])):
        print(f"{len(commands):5}  {place}\n       {commands[0][:400]}")
        sources = {next((w for w in command.split() if w.endswith(".rs")), command[:100]) for command in commands}
        if len(sources) > 1:
            print("       in", ", ".join(sorted(sources)[:20]))
    return sum(len(x) for x in places.values())


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("compiler")
    parser.add_argument("-j", type=int, default=6)
    parser.add_argument("--only", choices=PARTS)
    parser.add_argument("--rust")
    options = parser.parse_args()
    compiler, jobs = os.path.abspath(options.compiler), str(options.j)
    found, bad = 0, 0
    for part in [options.only] if options.only else PARTS:
        with tempfile.TemporaryDirectory(prefix="caught") as tmp:
            file = f"{tmp}/crashes"
            count = f"count:{file}"
            if part in ("ours", "crates"):
                bad += compile_all(options.j, {"ours": ours, "crates": crates}[part](compiler), count, tmp)
            elif part in ("ui", "crashes"):
                bad += with_tool(compiler, count, tmp, ["tools/upstream.py", "--suite", part, "--cc", "{cc}", "-j", jobs, *(["--rust", options.rust] if options.rust else [])], "--warnings")
            elif part == "trees":
                bad += with_tool(compiler, count, tmp, ["tools/realcrates.py", "{cc}", "--trees", "6", "-j", jobs], "--warnings --cap-lints=warn")
            elif part == "linked":
                for folder in ("tests/crates", "tests/crates_err"):
                    bad += with_tool(compiler, count, tmp, ["tests/crates.py", folder, "-j", jobs, "{cc}"], "--warnings")
            else:
                bad += with_tool(compiler, count, tmp, ["tools/bigtree.py", "{cc}", "-j", jobs], "--warnings --cap-lints=warn")
            print(f"== {part}", flush=True)
            found += report(file)
    print(f"{found} crashes were caught" + (f", and {bad} parts did not do their work" if bad else ""))
    sys.exit(found > 0 or bad > 0)


if __name__ == "__main__":
    main()

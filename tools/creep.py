#!/usr/bin/env python3
"""Did the compiler get slower? Milliseconds and instructions of COMMIT (HEAD) and of BASE (main), generated programs without the borrow checker.

    tools/creep.py [-n RUNS] [--note "WHAT LANDED"] [COMMIT [BASE]]

Measures an empty `main`; generated crates of a hundred and of a thousand files with about 1000 lines each (tools/manyfiles.py);
crates of others; and whole programs that cargo builds from nothing. With one thread (-j1) and eight; crates with one. If COMMIT is main,
BASE is what main was before. On the machine for timings, alone; about a minute once both are built.

`GREW ..` is printed for each that needs over 5 % more instructions. These are good to 0.5 %, those
of `empty` to 1 %: they depend on the image of the library too, so four are made for each compiler and the least counts. Times are the least of all runs, but
each commit is built once, and the layout of its code alone moves them: a change below 5 % has a `~`, and says nothing.

--note adds the numbers of COMMIT as a row to docs/CREEP.md.
"""
import argparse
import datetime
import json
import os
import re
import subprocess
import sys

import anywhere
import bigtree

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HOST = os.environ.get("ON") or os.environ.get("DERUST_HOST", "leaf")  # a series keeps its machine: the old rows are from leaf
ACCOUNT = "docs/CREEP.md"
LOCKS = "tests/creep"  # the crates of the whole programs
SOURCE_HOST = "leaf"  # tools/apps.py has fetched the crates there
SECONDS = 600
SPOKEN = re.compile(r"RESULT (.*)\n?")


def git(*words):
    return subprocess.run(["git", *words], cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip()


def commits(args):
    new, base = (git("rev-parse", "--verify", f"{x}^{{commit}}") for x in (args.commit, args.base))
    return new, base if base != new else git("rev-parse", "--verify", f"{new}^1^{{commit}}")


def build(new, base):
    """The paths there of the two compilers, built as they are shipped."""
    done = subprocess.run(["tools/leaf.sh", f"{base},{new}"], cwd=ROOT, env=dict(os.environ, DERUST_HOST=HOST), stdout=subprocess.PIPE, text=True)
    paths = re.findall(r"^pgo build (\S+)", done.stdout, re.M)
    if done.returncode != 0 or len(paths) != 2:
        sys.exit(f"creep.py: the compilers are not built\n{done.stdout}")
    return paths


# ---- what the machine needs ----


def crates_of(program):
    """The files in cargo's folder for a program and for the crates in its lock file."""
    with open(f"{ROOT}/{LOCKS}/{program}.lock") as f:
        found = re.findall(r'^name = "(.*)"\nversion = "(.*)"', f.read(), re.M)
    for name, version in found:
        yield f"cache/*/{name}-{version}.crate"
        yield f"index/*/.cache/{bigtree.index_file(name)}"


def send_crates():
    """Copies the crates of the whole programs, if they are not there yet, to a folder of their own: the index of crates in
    target/cargo-home is that of another day, and cargo wants both to fit."""
    programs = [x.removesuffix(".lock") for x in sorted(os.listdir(f"{ROOT}/{LOCKS}")) if x.endswith(".lock")]
    there = "~/src/derust/target/realcost/cargo/registry"
    known = subprocess.run(["ssh", HOST, f"cat {there}/creep-has"], stdin=subprocess.DEVNULL, capture_output=True, text=True).stdout
    if known.split() == programs:
        return
    # Crates for other systems are in the lock file, but were never fetched.
    patterns = "\n".join(["index/*/config.json", *(x for program in programs for x in crates_of(program))])
    pack = ["ssh", SOURCE_HOST, "cd ~/src/derust/target/apps/cargo/registry && bash -c 'while read -r x; do ls -d $x 2>/dev/null; done | tar c -T -'"]
    archives = " ".join(f"cache/*/{x}.crate" for x in programs)
    unpack = ["ssh", HOST, f"mkdir -p {there} && cd {there} && tar x && ls {archives} > /dev/null && printf '%s\\n' {' '.join(programs)} > creep-has"]
    packing = subprocess.run(pack, input=patterns.encode(), stdout=subprocess.PIPE, check=True)
    subprocess.run(unpack, input=packing.stdout, check=True)


def send_tools():
    """The scripts and projects of this folder, to target/realcost there."""
    files = ["-C", f"{ROOT}/tests", "bigtree", "creep", "-C", f"{ROOT}/tools", "creeprun.py", "realcost.py", "manyfiles.py", "cutfile.py"]
    packing = subprocess.run(["tar", "c", *files], env=dict(os.environ, COPYFILE_DISABLE="1"), stdout=subprocess.PIPE, check=True)
    subprocess.run(["ssh", HOST, "mkdir -p ~/src/derust/target/realcost && tar x -C ~/src/derust/target/realcost"], input=packing.stdout, check=True)


# ---- the account ----


def cell(number):
    return f"{number:.2f}" if number < 100 else f"{number:.0f}"


def add_rows(path, rows):
    """Puts rows below the last one of the first table of the account: what is below that is history."""
    with open(path) as f:
        lines = f.read().split("\n")
    first = next(i for i, x in enumerate(lines) if x.startswith("|---"))
    end = next(i for i in range(first, len(lines)) if not lines[i].startswith("|"))
    lines[end:end] = rows
    with open(path, "w") as f:
        f.write("\n".join(lines))


def columns(path):
    with open(path) as f:
        head = next(x for x in f if x.startswith("| Date |"))
    return [x.strip() for x in head.strip("|\n ").split("|")][3:]


def row(path, commit, note, numbers):
    """Date, commit and what has landed, then what the columns ask for."""
    first = [datetime.date.today().isoformat(), f"{commit[:8]} ({HOST})", note]
    return "| " + " | ".join(first + [cell(numbers[x]) if x in numbers else "-" for x in columns(path)]) + " |"


def main():
    global HOST
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("commit", nargs="?", default="HEAD")
    parser.add_argument("base", nargs="?", default="main")
    parser.add_argument("-n", type=int, default=15, metavar="RUNS")
    parser.add_argument("--note", metavar="TEXT")
    parser.add_argument("--on", choices=("leaf", "simbox"), help="only there (leaf); rows of different machines cannot be compared")
    parser.add_argument("--wait", type=int, metavar="SECONDS", help="so long for that machine, if it does not answer")
    args = parser.parse_args()
    HOST = anywhere.host("bench", args.on or HOST, args.wait)
    new, base = commits(args)
    compilers = build(new, base)
    if bigtree.send(HOST) != 0:
        sys.exit("creep.py: the crates of tests/bigtree were not copied")
    send_crates()
    send_tools()
    print(f"base {base[:8]}, new {new[:8]}, on {HOST}", flush=True)
    # LATER=1 creep.py: behind all others in the line of that machine, see tools/turn.py.
    later = "LATER=1 " if os.environ.get("LATER") else ""
    command = f"cd ~/src/derust && {later}ON={HOST} ./quiet timeout {SECONDS} python3 target/realcost/creeprun.py {' '.join(compilers)} {args.n}"
    done = subprocess.run(["ssh", HOST, command], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, text=True)
    print(SPOKEN.sub("", done.stdout), end="")
    result = SPOKEN.search(done.stdout)
    if done.returncode != 0 or not result:
        sys.exit("creep.py: the measurement has failed")
    if args.note:
        path = f"{ROOT}/{ACCOUNT}"
        add_rows(path, [row(path, new, args.note, json.loads(result[1]))])


if __name__ == "__main__":
    main()

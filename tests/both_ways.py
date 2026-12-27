#!/usr/bin/env python3
"""tests/both_ways.py COMPILER [--every N] [--jobs N] [FILE..]: programs of tests/ compiled in a process of their own and as a project (docs/design/engine.md).

Each file is tried as a program, and as a library that an empty program stands on. Both ways have to end alike and say the same, and the programs to do the same.
Without files those of FOLDERS, of which --every N takes each Nth."""
import argparse
import glob
import os
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

FOLDERS = ["all_errors", "core", "panic", "realstd", "reject*", "run*", "spec*", "warn*"]
# What only one of the two says, and what is another number each time.
NOISE = re.compile(r"(?m)^(derust: (compiling the library|waiting for another compiler)|project: ).*\n|\x1b\[[0-9;]*m|build \d+")
SECONDS = 60


def files(every):
    found = sorted(x for folder in FOLDERS for x in glob.glob(f"tests/{folder}/*.rs"))
    return found[::every]


def options(file):
    with open(file, errors="replace") as f:
        first = f.readline()
    return first.removeprefix("// flags: ").split() if first.startswith("// flags: ") else []


def run(command, **more):
    try:
        done = subprocess.run(command, capture_output=True, timeout=SECONDS, **more)
    except subprocess.TimeoutExpired:
        return "no end", "", ""
    return done.returncode, done.stdout.decode(errors="replace"), done.stderr.decode(errors="replace")


def result(code, said, folder, program):
    """What can be compared: how the compiler ended, what it said, and what the program does."""
    does = None
    if code == 0 and os.path.exists(program):
        ended, out, err = run([program], cwd=folder)
        does = ended, out, re.sub(r"thread '(.*?)' \(\d+\)", r"thread '\1'", err)
    return code, NOISE.sub("", said).replace(folder, "@").strip(), does


def plan(calls):
    """The text for DERUST_WORLD: each call stands on all before it."""
    here = os.getcwd()
    return "".join("\x1f".join([kind, " ".join(map(str, range(i))), f"\x1d{here}", *words]) + "\n" for i, (kind, words) in enumerate(calls))


def tried(compiler, file, library):
    """The results of both ways."""
    env = dict(os.environ, RUSTC_BOOTSTRAP="1")
    both = []
    for project in (False, True):
        with tempfile.TemporaryDirectory() as folder:
            name = re.sub(r"\W", "_", os.path.basename(file).removesuffix(".rs"))
            own = options(file)
            words = [*own, file, "--out-dir", folder, *(() if "--crate-name" in own else ("--crate-name", name))]
            if library:
                words += ["--crate-type", "lib", "--emit=metadata,link"]
            calls = [("L" if library else "P", words)]
            if project:
                if library:
                    with open(f"{folder}/empty.rs", "w") as f:
                        f.write("fn main() {}\n")
                    calls.append(("P", [f"{folder}/empty.rs", "--out-dir", folder, "--edition", "2021"]))
                with open(f"{folder}/plan", "w") as f:
                    f.write(plan(calls))
                code, _, said = run([compiler, "x.rs", "-j2"], env=dict(env, DERUST_WORLD=f"{folder}/plan"))
            else:
                code, _, said = run([compiler, *words, "-j2"], env=env)
            both.append(result(code, said, folder, f"{folder}/{name}"))
    return both


def differs(compiler, file, library):
    alone, project = tried(compiler, file, library)
    what = [name for name, a, b in zip(("exit", "messages", "program"), alone, project) if a != b]
    return what and (file, library, what, alone, project)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("compiler")
    parser.add_argument("files", nargs="*")
    parser.add_argument("--every", type=int, default=1)
    parser.add_argument("--jobs", type=int, default=os.cpu_count())
    parser.add_argument("--long", type=int, default=300, help="so much of what each says is shown")
    args = parser.parse_args()
    compiler = os.path.abspath(args.compiler)
    cases = [(x, library) for x in args.files or files(args.every) for library in (False, True)]
    with ThreadPoolExecutor(args.jobs) as pool:
        bad = [x for x in pool.map(lambda case: differs(compiler, *case), cases) if x]
    for file, library, what, alone, project in bad:
        print(f"BAD {file}{' as a library' if library else ''}: {', '.join(what)}")
        for name, a, b in zip(("exit", "messages", "program"), alone, project):
            if a != b:
                print(f"    {name} alone:      {str(a)[-args.long:]!r}\n    {name} in project: {str(b)[-args.long:]!r}")
    print(f"both_ways: {len(cases)} cases, {len(bad)} bad")
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()

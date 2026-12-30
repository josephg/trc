#!/usr/bin/env python3
"""tests/both_ways.py COMPILER [--every N] [--jobs N] [--target T] [FILE..]: programs of tests/ compiled in a process of their own and as a project (docs/design/engine.md).

Each file is tried as a program, and as a library that an empty program stands on. Both ways have to end alike and say the same, and the programs to do the same.
Without files those of FOLDERS, of which --every N takes each Nth. What only a borrow checker rejects (needs_borrowck.txt) is not run, as derust has none for now:
such a program is wrong, and may print anything."""
import argparse
import glob
import os
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

os.environ.setdefault("DERUST_BORROWCK", "no")  # tests/borrowck.py has the tests of the borrow checker

FOLDERS = ["all_errors", "core", "panic", "realstd", "reject*", "run*", "spec*", "warn*"]
# What only one of the two says, and what is another number each time.
NOISE = re.compile(r"(?m)^(derust: (compiling the library|waiting for another compiler)|project: ).*\n|\x1b\[[0-9;]*m|build \d+")
SECONDS = 60
# Differences that are known and wait to be mended: they are shown and counted, and only others are bad. One that is gone is told, so that it goes from here.
KNOWN = {
    # An error that a project does not tell.
    "reject_gaps/const_dangling_unit": "a dangling reference to a value without a size, in a constant",
    # A value that is used after it has moved is seen where drops are kept track of: in a project always, alone only if something in the crate may need one.
    "reject_borrowck/fnonce": "alone it is accepted: nothing in it needs a drop",
    "reject_borrowck/generic": "the same",
    # A library of a project is not read again once its declarations are known.
    "reject_gaps/syntax_first_after_types": "as a library: the errors beside one of syntax",
    # Programs that do something else.
    "panic/16_promoted_late": "the column of a panic in a promoted constant",
    "realstd/backtrace_stripped": "a fn twice in the list",
    # Other words, another order, addresses.
    "reject_gaps/opaque_alias_pair_meets": "",
}
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "needs_borrowck.txt")) as names:
    NOT_RUN = set(names.read().split())
# The same for wasm: other words where a fn of C is not there, or something else is wrong first.
KNOWN_ON_WASM = {
    "run_libc/extern_statics": "one error of two",
    "run_linux/asm_align": "the `asm!` is told, alone the signature of a fn in it",
    "run_linux/asm_many_names": "the same",
}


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


def result(code, said, folder, program, runner, is_run):
    """What can be compared: how the compiler ended, what it said, and what the program does."""
    does = None
    if code == 0 and os.path.exists(program) and not is_run:
        does = "is there, but not run"
    elif code == 0 and os.path.exists(program):
        ended, out, err = run([*runner, program], cwd=folder)
        # The number of a thread, and the places of code in a backtrace without names.
        err = re.sub(r"thread '(.*?)' \(\d+\)", r"thread '\1'", err)
        does = ended, out, re.sub(r"(?m)^ *\d+: +0x[0-9a-f]+ - <unknown>.*\n", "", err).replace(folder, "@")
    return code, NOISE.sub("", said).replace(folder, "@").strip(), does


def plan(calls):
    """The text for DERUST_WORLD: each call stands on all before it."""
    here = os.getcwd()
    return "".join("\x1f".join([kind, " ".join(map(str, range(i))), f"\x1d{here}", *words]) + "\n" for i, (kind, words) in enumerate(calls))


def tried(compiler, file, library, target):
    """The results of both ways."""
    env = dict(os.environ, RUSTC_BOOTSTRAP="1")
    both = []
    for project in (False, True):
        with tempfile.TemporaryDirectory() as folder:
            name = re.sub(r"\W", "_", os.path.basename(file).removesuffix(".rs"))
            own = options(file)
            words = [*own, *target, file, "--out-dir", folder, *(() if "--crate-name" in own else ("--crate-name", name))]
            if library:
                words += ["--crate-type", "lib", "--emit=metadata,link"]
            calls = [("L" if library else "P", words)]
            if project:
                if library:
                    with open(f"{folder}/empty.rs", "w") as f:
                        f.write("fn main() {}\n")
                    calls.append(("P", [f"{folder}/empty.rs", "--out-dir", folder, "--edition", "2021", *target]))
                with open(f"{folder}/plan", "w") as f:
                    f.write(plan(calls))
                code, _, said = run([compiler, "x.rs", "-j2"], env=dict(env, DERUST_WORLD=f"{folder}/plan"))
            else:
                code, _, said = run([compiler, *words, "-j2"], env=env)
            wasm = any("wasm" in x for x in target)
            both.append(result(code, said, folder, f"{folder}/{name}{'.wasm' if wasm else ''}", ["wasmtime"] if wasm else [], file not in NOT_RUN))
    return both


def differs(compiler, file, library, target):
    alone, project = tried(compiler, file, library, target)
    what = [name for name, a, b in zip(("exit", "messages", "program"), alone, project) if a != b]
    # Also if both do: the code of a crash of the compiler, see core/src/internal.rs.
    if 70 in (alone[0], project[0]):
        what.append("a crash of the compiler")
    return what and (file, library, what, alone, project)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("compiler")
    parser.add_argument("files", nargs="*")
    parser.add_argument("--every", type=int, default=1)
    parser.add_argument("--jobs", type=int, default=os.cpu_count())
    parser.add_argument("--target", help="programs for wasm are run by wasmtime")
    parser.add_argument("--long", type=int, default=300, help="so much of what each says is shown")
    args = parser.parse_args()
    compiler = os.path.abspath(args.compiler)
    cases = [(x, library) for x in args.files or files(args.every) for library in (False, True)]
    with ThreadPoolExecutor(args.jobs) as pool:
        bad = [x for x in pool.map(lambda case: differs(compiler, *case, ["--target", args.target] if args.target else []), cases) if x]
    all_known = {**KNOWN, **(KNOWN_ON_WASM if "wasm" in (args.target or "") else {})}
    short = lambda file: file.removeprefix("tests/").removesuffix(".rs")
    seen = {short(x[0]) for x in bad}
    for name in () if args.target else sorted({short(x) for x, _ in cases} & all_known.keys() - seen):
        print(f"no longer different, take it out of KNOWN: {name}")
    known, bad = [x for x in bad if short(x[0]) in all_known], [x for x in bad if short(x[0]) not in all_known]
    if known:
        print("known:", ", ".join(sorted({short(x[0]) for x in known})))
    for file, library, what, alone, project in bad:
        print(f"BAD {file}{' as a library' if library else ''}: {', '.join(what)}")
        for name, a, b in zip(("exit", "messages", "program"), alone, project):
            if a != b:
                print(f"    {name} alone:      {str(a)[-args.long:]!r}\n    {name} in project: {str(b)[-args.long:]!r}")
    print(f"both_ways: {len(cases)} cases, {len(known)} known to differ, {len(bad)} bad; {len({x for x, _ in cases} & NOT_RUN)} programs that only a borrow checker rejects are compiled, but not run")
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()

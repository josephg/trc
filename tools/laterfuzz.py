#!/usr/bin/env python3
"""Variables that get their value after the `let`: `let x = e;` becomes `let x; x = e;`.

    tools/laterfuzz.py --cc COMPILER [-n PROGRAMS] [-s SEED] [-j JOBS] [--cc-args "OPTIONS"] [--tmp DIR]

Each seed takes one of our test programs and changes some of its `let` in that way. What the program does must not
change. rustc decides: what it rejects is left out (a borrow of a temporary, for instance, does not live long
enough then), and derust's program has to print what rustc's prints.
"""
import argparse
import collections
import concurrent.futures
import glob
import os
import random
import re
import resource
import signal
import subprocess
import sys
import tempfile
import rustversion  # rustc of the version that we follow
os.environ['RUSTC_BOOTSTRAP'] = '1'  # some of the programs need a feature

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LET = re.compile(r"(?<!if )(?<!while )(?<!&& )\blet (mut )?([a-z_][a-z0-9_]*) = ")
OTHER_SYSTEMS = re.compile(r"/run_(freebsd|linux|libc|chunks|lex)/")
# Prints whether two equal fns have one address, which rustc answers in another way with -O.
LEFT_OUT = {"tests/core/40_fn_ptr.rs"}
# How rustc's program ends when the test itself does what is undefined, which only shows with -O. A panic is SIGABRT.
UNDEFINED = {-signal.SIGILL, -signal.SIGTRAP, -signal.SIGSEGV, -signal.SIGBUS}
EDITION = re.compile(r"^// edition: (\d+)", re.M)


def sources():
    """Test programs with something to change."""
    found = []
    for path in sorted(glob.glob(f"{ROOT}/tests/run*/*.rs") + glob.glob(f"{ROOT}/tests/core/*.rs")):
        if OTHER_SYSTEMS.search(path) or os.path.relpath(path, ROOT) in LEFT_OUT:
            continue
        with open(path) as f:
            text = f.read()
        if LET.search(text):
            found.append((path, text))
    return found


def change(text, rng):
    """Changes each `let` with the same chance, which differs from program to program, and at least one."""
    places = list(LET.finditer(text))
    chance = rng.choice([0.1, 0.5, 1.0])
    chosen = {m.start() for m in places if rng.random() < chance} or {rng.choice(places).start()}

    def later(m):
        if m.start() not in chosen or m[2] == "_":
            return m[0]
        return f"let {m[1] or ''}{m[2]}; {m[2]} = "

    return LET.sub(later, text)


def limit():
    resource.setrlimit(resource.RLIMIT_CPU, (20, 20))
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))


def run(command, seconds=60):
    """(exit code, output, errors), or None if it does not end."""
    try:
        done = subprocess.run(command, capture_output=True, timeout=seconds, preexec_fn=limit)
    except subprocess.TimeoutExpired:
        return None
    return done.returncode, done.stdout, done.stderr


def test(seed, programs, args):
    """(what came out, message)"""
    rng = random.Random(seed)
    path, text = rng.choice(programs)
    base = f"{args.tmp}/l{seed}"
    with open(f"{base}.rs", "w") as f:
        f.write(change(text, rng))
    edition = EDITION.search(text)
    options = ["--edition", edition[1] if edition else "2021"]
    optimise = ["-O"] if seed % 2 else []

    checks = [] if optimise else ["-Coverflow-checks=on"]
    built = run(["rustc", *options, *optimise, *checks, "-Awarnings", "-Cpanic=abort", f"{base}.rs", "-o", f"{base}.r"])
    if built is None or built[0] != 0:
        return "rejected", ""
    expected = run([f"{base}.r"])
    if expected is None or run([f"{base}.r"]) != expected:
        return "not the same twice", ""
    if expected[0] in UNDEFINED:
        return "undefined", ""

    name = f"seed {seed} ({os.path.relpath(path, ROOT)})"
    built = run([args.cc, *args.cc_args.split(), *options, *optimise, "-C", "panic=abort", f"{base}.rs", "-o", f"{base}.d"])
    if built is None or built[0] != 0:
        errors = built[2].decode(errors="replace") if built else "does not end"
        return "COMPILE", f"{name}: COMPILE {errors.strip()[:200]}"
    got = run([f"{base}.d"])
    if got is None or got[:2] != expected[:2]:
        return "DIFF", f"{name}: DIFF, exit {got and got[0]}, rustc's {expected[0]}"
    for suffix in [".rs", ".r", ".d"]:
        os.remove(base + suffix)
    return "ok", ""


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--cc", required=True)
    parser.add_argument("--cc-args", default="")
    parser.add_argument("-n", type=int, default=100)
    parser.add_argument("-s", type=int, default=1)
    parser.add_argument("-j", type=int, default=4)
    parser.add_argument("--tmp")
    args = parser.parse_args()
    args.tmp = args.tmp or tempfile.mkdtemp()
    os.makedirs(args.tmp, exist_ok=True)
    programs = sources()
    counts = collections.Counter()
    with concurrent.futures.ThreadPoolExecutor(args.j) as pool:
        for result, message in pool.map(lambda seed: test(seed, programs, args), range(args.s, args.s + args.n)):
            counts[result] += 1
            if message:
                print(message, flush=True)
    print(dict(counts))
    return 1 if counts["DIFF"] or counts["COMPILE"] else 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""derust compiled by derust must be the same compiler as derust compiled by rustc.

    tools/selfhost.py COMPILER [-j N] [--all | --part K | --only FILE..]

COMPILER, made by rustc, compiles core/ twice, without and with -O. Each of the two then compiles the tests, with and without -O
and for wasm, and has to make the same bytes and to say the same as COMPILER does.
The tests are in PARTS parts, and one is taken, which takes about a minute on a machine that does nothing else. Which one depends on the source of the compiler: so each
commit has its own, on any machine, and in time all have their turn. --part: that one; --all: all of them, four minutes on a machine
with 16 cores that does nothing else; FILE..: only these.
"""
import argparse
import concurrent.futures
import glob
import os
import re
import shlex
import subprocess
import sys
import tempfile
import time
import zlib
import rustversion  # rustc of the version that we follow

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WASM = "wasm32-wasip1"
HOST = "aarch64-apple-darwin" if sys.platform == "darwin" else "x86_64-unknown-linux-gnu"
OPTIONS = [[], ["-O"], ["-O", "--target", WASM]]
TESTS = ["tests/run*/*.rs", "tests/core/*.rs", "tests/panic/*.rs", "tests/realstd/*.rs", "tests/reject*/*.rs"]
# How many seconds one compilation of a test may take, and one of core/.
SECONDS, SECONDS_CORE = 120, 600
# The same in CPU seconds for the compilation of a test. The library has no such limit: derust-debug is slow code, and needs 12 s for core alone on a fast machine.
CPU_SECONDS = 90
LIMITED = ["sh", "-c", f'ulimit -t {CPU_SECONDS}; exec "$@"', "sh"]
# Each build of the compiler has its own number, and says it where something went wrong within.
NUMBER = re.compile(r", build \d+")
SHOWN = 10
PARTS = 16
NAMES = ["derust-debug", "derust-O"]


def build(compiler, folder, optimised):
    """core/ compiled by COMPILER: the path of the new compiler, or None."""
    name = NAMES[optimised]
    environment = dict(os.environ, RUSTC=compiler, CARGO_TARGET_DIR=f"{folder}/{name}-target", CARGO_NET_OFFLINE="true",
                       RUSTFLAGS="", CARGO_PROFILE_DEV_OPT_LEVEL="0", CARGO_PROFILE_DEV_OVERFLOW_CHECKS="false")
    command = ["cargo", "build"] + ["--release"] * optimised
    done = subprocess.run(command, cwd=f"{ROOT}/core", env=environment, capture_output=True, text=True, timeout=SECONDS_CORE)
    if done.returncode != 0:
        print(f"{name}: derust cannot compile core/:\n{done.stderr[-3000:]}")
        return None
    return f"{folder}/{name}-target/{'release' if optimised else 'debug'}/derust"


def flags(file):
    """The options and the edition that a test wants for itself."""
    with open(file, errors="replace") as f:
        text = f.read()
    own = shlex.split(text.split("\n", 1)[0][len("// flags: "):]) if text.startswith("// flags: ") else []
    edition = re.search(r"(?m)^// edition: *(\d+)", text)
    return own + (["--edition", edition[1]] if edition else [])


def compile_test(compiler, cache, file, options, output):
    """What COMPILER makes of a test: how it ended, what it said and the bytes of the program."""
    command = [*LIMITED, compiler, *flags(file), *options, "-j", "2", file, "-o", output]
    try:
        done = subprocess.run(command, cwd=ROOT, env=dict(os.environ, DERUST_CACHE=cache), capture_output=True, text=True, errors="replace", timeout=SECONDS)
    except subprocess.TimeoutExpired:
        return "too slow", "", b""
    made = b""
    if os.path.exists(output):
        with open(output, "rb") as f:
            made = f.read()
        os.unlink(output)
    return done.returncode, NUMBER.sub(", build ID", done.stderr), made


def make_library(compiler, cache):
    """The images of the library, which all other compilations read, so that none has to wait for them: what went wrong, or None. They are not compared: no two are the same."""
    command = [compiler, "--make-std", HOST, WASM]
    try:
        done = subprocess.run(command, env=dict(os.environ, DERUST_CACHE=cache), capture_output=True, text=True, errors="replace", timeout=SECONDS_CORE)
    except subprocess.TimeoutExpired:
        return f"takes more than {SECONDS_CORE} s for the library"
    return f"cannot make the library, ends with {done.returncode}: {done.stderr[-1000:]}" if done.returncode else None


def first_difference(one, other):
    """The first place where two texts or files differ."""
    return next((i for i, (x, y) in enumerate(zip(one, other)) if x != y), min(len(one), len(other)))


def difference(expected, found):
    """How two results of compile_test differ, or None."""
    if expected[0] != found[0]:
        return f"ends with {found[0]} instead of {expected[0]}: {found[1][:300]}"
    if expected[1] != found[1]:
        at = first_difference(expected[1], found[1])
        start = max(at - 60, 0)
        return f"says something else, from character {at} on: {found[1][start:at + 200]!r} instead of {expected[1][start:at + 200]!r}"
    if expected[2] != found[2]:
        at = first_difference(expected[2], found[2])
        return f"makes another program, from byte {at} on, {len(found[2])} bytes instead of {len(expected[2])}"
    return None


def fault_of_both(file, options, result):
    """What is wrong with what COMPILER itself makes of a test: if all fail alike, nothing was compared."""
    if result[0] not in (0, 1):
        return f"ends with {result[0]}: {result[1][-300:]}"
    foreign = r"run_(freebsd|linux|libc)/|panic/08_mul_usize" if options and WASM in options or sys.platform == "darwin" else r"run_freebsd/|panic/08_mul_usize"
    if result[0] == 1 and "/reject" not in file and not re.search(foreign, file):
        return f"is rejected: {result[1][:300]}"
    return None


def part_of_commit():
    """Which part this commit has: from the text of the compiler, as where the tests run there may be no git."""
    seed = 0
    for path in sorted(glob.glob("core/src/**/*.rs", recursive=True)):
        with open(path, "rb") as f:
            seed = zlib.crc32(f.read(), seed)
    return seed % PARTS


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("compiler")
    parser.add_argument("-j", type=int, default=int(os.environ.get("JOBS", "4")))
    parser.add_argument("--all", action="store_true")
    parser.add_argument("--part", type=int)
    parser.add_argument("--only", nargs="+")
    arguments = parser.parse_args()
    os.chdir(ROOT)
    compiler = os.path.abspath(arguments.compiler)
    tests, which = arguments.only or sorted(f for pattern in TESTS for f in glob.glob(pattern)), ""
    if not arguments.only and not arguments.all:
        part = part_of_commit() if arguments.part is None else arguments.part % PARTS
        tests, which = tests[part::PARTS], f" (--part {part} of {PARTS})"
    with tempfile.TemporaryDirectory() as folder, concurrent.futures.ThreadPoolExecutor(arguments.j) as pool:
        start = time.time()
        made = [build(compiler, folder, optimised) for optimised in (False, True)]
        built = time.time()
        jobs = [(file, options) for options in OPTIONS for file in tests]

        def outputs(who, number):
            work = lambda job: compile_test(who, f"{folder}/cache{number}", *job[1], f"{folder}/{number}-{job[0]}")
            fault = make_library(who, f"{folder}/cache{number}")
            if fault:
                bad.append(f"BAD {['COMPILER', *NAMES][number]}: {fault}")
                return None
            return list(pool.map(work, enumerate(jobs)))

        bad = ["BAD: derust cannot compile core/"] * made.count(None)
        expected = outputs(compiler, 0)
        for (file, options), result in zip(jobs, expected or []):
            fault = fault_of_both(file, options, result)
            if fault:
                bad.append(f"BAD COMPILER: {file} {' '.join(options)}: {fault}")
        compiled = sum(result[0] == 0 for result in expected or [])
        for name, number, who in zip(NAMES, (1, 2), made):
            if who is None or expected is None:
                continue
            for (file, options), a, b in zip(jobs, expected, outputs(who, number) or []):
                fault = difference(a, b)
                if fault:
                    bad.append(f"BAD {name}: {file} {' '.join(options)}: {fault}")
    for line in bad[:SHOWN]:
        print(line)
    print(f"selfhost: {len(jobs)} programs{which}, of which {compiled} compile, two compilers, {len(bad)} faults; {built - start:.0f} s for these and {time.time() - built:.0f} s for the tests")
    sys.exit(bool(bad))


main()

#!/usr/bin/env python3
"""derust compiled by derust must be the same compiler as derust compiled by rustc.

    tools/selfhost.py COMPILER [-j N] [--only FILE..]

COMPILER, made by rustc, compiles core/ twice, without and with -O. Each of the two then compiles the tests, with and without -O
and for wasm, and has to make the same bytes and to say the same as COMPILER does; also the images of the library must be the same.
FILE..: only these tests.
"""
import argparse
import concurrent.futures
import glob
import os
import shlex
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WASM = "wasm32-wasip1"
HOST = "aarch64-apple-darwin" if sys.platform == "darwin" else "x86_64-unknown-linux-gnu"
OPTIONS = [[], ["-O"], ["-O", "--target", WASM]]
TESTS = ["tests/run*/*.rs", "tests/core/*.rs", "tests/panic/*.rs", "tests/realstd/*.rs", "tests/reject*/*.rs"]
# How many seconds one compilation of a test may take, and one of core/.
SECONDS, SECONDS_CORE = 60, 600
SHOWN = 10
NAMES = ["derust-debug", "derust-O"]


def build(compiler, folder, optimised):
    """core/ compiled by COMPILER: the path of the new compiler, or None."""
    name = NAMES[optimised]
    environment = dict(os.environ, RUSTC=compiler, CARGO_TARGET_DIR=f"{folder}/{name}-target", CARGO_NET_OFFLINE="true",
                       RUSTFLAGS="", CARGO_PROFILE_DEV_OPT_LEVEL="0")
    command = ["cargo", "build"] + ["--release"] * optimised
    done = subprocess.run(command, cwd=f"{ROOT}/core", env=environment, capture_output=True, text=True, timeout=SECONDS_CORE)
    if done.returncode != 0:
        print(f"{name}: derust cannot compile core/:\n{done.stderr[-3000:]}")
        return None
    return f"{folder}/{name}-target/{'release' if optimised else 'debug'}/derust"


def flags(file):
    """The options that a test wants for itself."""
    with open(file, errors="replace") as f:
        first = f.readline()
    return shlex.split(first[len("// flags: "):]) if first.startswith("// flags: ") else []


def compile_test(compiler, cache, file, options, output):
    """What COMPILER makes of a test: how it ended, what it said and the bytes of the program."""
    command = [compiler, *flags(file), *options, "-j", "2", file, "-o", output]
    try:
        done = subprocess.run(command, cwd=ROOT, env=dict(os.environ, DERUST_CACHE=cache), capture_output=True, text=True, errors="replace", timeout=SECONDS)
    except subprocess.TimeoutExpired:
        return "too slow", "", b""
    made = b""
    if os.path.exists(output):
        with open(output, "rb") as f:
            made = f.read()
        os.unlink(output)
    return done.returncode, done.stderr, made


def images(compiler, cache):
    """The images of the library that COMPILER makes: name -> bytes. They come first, as all other compilations read them."""
    done = subprocess.run([compiler, "--make-std", HOST, WASM], env=dict(os.environ, DERUST_CACHE=cache),
                          capture_output=True, text=True, timeout=SECONDS_CORE)
    if done.returncode != 0:
        return {"error": done.stderr.encode()}
    found = {}
    for path in glob.glob(f"{cache}/**", recursive=True):
        if os.path.isfile(path):
            with open(path, "rb") as f:
                found[os.path.relpath(path, cache)] = f.read()
    return found


def difference(expected, found):
    """How two results of compile_test differ, or None."""
    if expected[0] != found[0]:
        return f"ends with {found[0]} instead of {expected[0]}: {found[1][:300]}"
    if expected[1] != found[1]:
        return f"says something else: {found[1][:200]!r} instead of {expected[1][:200]!r}"
    if expected[2] != found[2]:
        at = next((i for i, (x, y) in enumerate(zip(expected[2], found[2])) if x != y), min(len(expected[2]), len(found[2])))
        return f"makes another program, from byte {at} on, {len(found[2])} bytes instead of {len(expected[2])}"
    return None


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("compiler")
    parser.add_argument("-j", type=int, default=int(os.environ.get("JOBS", "4")))
    parser.add_argument("--only", nargs="+")
    arguments = parser.parse_args()
    os.chdir(ROOT)
    compiler = os.path.abspath(arguments.compiler)
    tests = arguments.only or sorted(f for pattern in TESTS for f in glob.glob(pattern))
    with tempfile.TemporaryDirectory() as folder, concurrent.futures.ThreadPoolExecutor(arguments.j) as pool:
        made = [build(compiler, folder, optimised) for optimised in (False, True)]
        jobs = [(file, options) for options in OPTIONS for file in tests]

        def outputs(who, number):
            work = lambda job: compile_test(who, f"{folder}/cache{number}", *job[1], f"{folder}/{number}-{job[0]}")
            return images(who, f"{folder}/cache{number}"), list(pool.map(work, enumerate(jobs)))

        images_expected, expected = outputs(compiler, 0)
        bad = ["BAD: derust cannot compile core/"] * made.count(None)
        for name, number, who in zip(NAMES, (1, 2), made):
            if who is None:
                continue
            images_found, found = outputs(who, number)
            bad += [f"BAD {name}: another image of the library, {x}: {len(images_found.get(x, b''))} bytes instead of {len(images_expected.get(x, b''))}"
                    for x in sorted({*images_expected, *images_found}) if images_expected.get(x) != images_found.get(x)]
            for (file, options), a, b in zip(jobs, expected, found):
                fault = difference(a, b)
                if fault:
                    bad.append(f"BAD {name}: {file} {' '.join(options)}: {fault}")
    for line in bad[:SHOWN]:
        print(line)
    print(f"selfhost: {len(jobs)} programs, two compilers, {len(bad)} faults")
    sys.exit(bool(bad))


main()

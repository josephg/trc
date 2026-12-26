#!/usr/bin/env python3
"""simdfuzz.py --cc COMPILER [-n N] [-s SEED] [-t wasm32-wasip1] [--avx512] [--tmp DIR]
N stable fns of core::arch for this machine (or wasm), chosen by SEED, called with operands that depend on it too: what they give in a program of rustc and in one of derust with
`--std real`. tools/neontest.py writes the program; without a seed it takes all of the fns. On x86-64 those that read or write memory by a mask or indices follow, all of them each
time, in a program of tools/gathertest.py."""
import argparse
import atexit
import os
import platform
import shutil
import subprocess
import sys
import tempfile

import rustversion  # rustc of the version that we follow

TOOLS = os.path.dirname(os.path.abspath(__file__))
# What neontest.py and gathertest.py want of a processor with AVX-512.
WANTED = ("avx512vbmi", "avx512_vbmi2", "avx512_bitalg", "avx512_vnni", "gfni", "vaes", "vpclmulqdq")


def parse():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--cc", required=True)
    parser.add_argument("-n", type=int, default=100)
    parser.add_argument("-s", type=int, default=0)
    parser.add_argument("-j", type=int, default=1)
    parser.add_argument("-t")
    parser.add_argument("--tmp")
    parser.add_argument("--avx512", action="store_true", help="those of AVX-512, on a machine that has it")
    return parser.parse_args()


def run(command):
    environment = dict(os.environ, RUSTC_BOOTSTRAP="1")
    return subprocess.run(["bash", "-c", 'ulimit -t 60; exec "$@"', "x", *command], capture_output=True, text=True, errors="replace", env=environment)


def compare(args, program, count):
    """Compiles and runs `program` with both. How many lines are the same, and how many are not; `count`: so many are bad if it cannot be compiled."""
    target = ["--target", args.t] if args.t else []
    runner = ["wasmtime", "run"] if args.t and "wasm" in args.t else []
    said = []
    for compiler, ending in ((["rustc", "-A", "warnings", "-C", "panic=abort"], ".r"), ([args.cc, "--std", "real"], ".d")):
        built = run([*compiler, *target, "--edition", "2021", f"{program}.rs", "-o", program + ending])
        if built.returncode:
            print(f"{compiler[0]}: " + "\n".join([line for line in built.stderr.splitlines() if "error" in line][:3]))
            return 0, 0 if ending == ".r" else count
        said.append(run([*runner, program + ending]))
    theirs, ours = said
    a, b = theirs.stdout.splitlines(), ours.stdout.splitlines()
    different = [(x, y) for x, y in zip(a, b) if x != y]
    for x, y in different[:20]:
        print(f"rustc {x} | {y}")
    if theirs.returncode != ours.returncode:
        print(f"exit {theirs.returncode} | {ours.returncode}, after {b[-1] if b else 'nothing'}")
    return len(a) - len(different), len(different) + abs(len(a) - len(b)) + (theirs.returncode != ours.returncode)


def generate(tool, *arguments):
    subprocess.run([sys.executable, f"{TOOLS}/{tool}", *map(str, arguments)], check=True, stdout=subprocess.DEVNULL)


def main():
    args = parse()
    temporary = args.tmp or tempfile.mkdtemp(prefix="simdfuzz.")
    if not args.tmp:
        atexit.register(shutil.rmtree, temporary)
    directory = f"{temporary}/s{args.s}"
    features = ""
    if os.path.exists("/proc/cpuinfo"):
        with open("/proc/cpuinfo") as f:
            features = f.read()
    has_avx512 = not args.t and all(name in features for name in WANTED)
    # Every other seed takes AVX-512 where there is all of it.
    avx512 = args.avx512 or args.s % 2 == 1 and has_avx512
    x86 = not args.t and platform.machine() in ("x86_64", "AMD64")
    which = ["-w"] if args.t and "wasm" in args.t else ["-x"] + ["--avx512"] * avx512 if x86 else []
    generate("neontest.py", *which, "--seed", args.s, directory, args.n)
    results = [compare(args, f"{directory}/n00", args.n)]
    if x86 and "avx2" in features:
        for more in [[], ["--avx512"]] if has_avx512 else [[]]:
            program = f"{directory}/memory{len(more)}"
            generate("gathertest.py", *more, "--seed", args.s, f"{program}.rs")
            results.append(compare(args, program, 1))
    good, bad = map(sum, zip(*results))
    print(f"{good} ok, {bad} bad")
    # What rustc does not compile is a fault of the tools.
    sys.exit(bad != 0 or any(result == (0, 0) for result in results))


main()

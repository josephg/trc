#!/usr/bin/env python3
"""Do two compilers give the same programs, byte for byte, and say the same of what they reject? For changes that only move or tidy code.

    tools/samebytes.py OLD NEW [-j JOBS] [--every N]

Compiles the programs of tests/ for all targets, without options, with -O and with -g. --every N takes every Nth program only,
another part of them for each target and option.
"""
import argparse
import concurrent.futures
import glob
import os
import subprocess
import sys
import tempfile

TARGETS = ["aarch64-apple-darwin", "x86_64-unknown-linux-gnu", "x86_64-unknown-freebsd", "wasm32-wasip1"]
OPTIONS = [[], ["-O"], ["-g"]]
SECONDS = 20


def outcome(compiler, source, options, program):
    """(exit code, what was said, the bytes of the program)"""
    limited = ["sh", "-c", f'ulimit -t {SECONDS}; exec "$@"', "sh", compiler, source, "-o", program, *options]
    environment = dict(os.environ, RUSTC_BOOTSTRAP="1")
    done = subprocess.run(limited, capture_output=True, env=environment)
    made = b""
    if os.path.exists(program):
        with open(program, "rb") as f:
            made = f.read()
        os.remove(program)
    return done.returncode, done.stderr, made


def compare(job):
    old, new, source, options, folder = job
    with tempfile.TemporaryDirectory(dir=folder) as own:
        # The name of the program stands in some of them.
        program = os.path.join(own, "program")
        before, after = (outcome(compiler, source, options, program) for compiler in (old, new))
    parts = [name for name, x, y in zip(("exit code", "messages", "program"), before, after) if x != y]
    return f"{source} {' '.join(options)}: {', '.join(parts)}" if parts else None


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("old")
    parser.add_argument("new")
    parser.add_argument("-j", type=int, default=5)
    parser.add_argument("--every", type=int, default=1, metavar="N")
    args = parser.parse_args()
    old, new = os.path.abspath(args.old), os.path.abspath(args.new)
    os.chdir(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    sources = sorted(glob.glob("tests/*/*.rs"))
    for compiler in (old, new):
        subprocess.run([compiler, "--make-std", *TARGETS], check=True, stderr=subprocess.DEVNULL)

    ways = [["--target", target, *options] for target in TARGETS for options in OPTIONS]
    with tempfile.TemporaryDirectory() as folder, concurrent.futures.ThreadPoolExecutor(args.j) as pool:
        jobs = [(old, new, source, way, folder) for i, way in enumerate(ways) for source in sources[i % args.every::args.every]]
        differ = [x for x in pool.map(compare, jobs) if x]
    print("\n".join(differ[:40]))
    print(f"samebytes: {len(jobs)} compared, {len(differ)} differ")
    return 1 if differ else 0


if __name__ == "__main__":
    sys.exit(main())

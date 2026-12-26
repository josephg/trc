#!/usr/bin/env python3
"""crash.py COMPILER : a compiler that touches memory that is not there says where in its code that was, what it compiled, and still ends by the signal."""
import os
import re
import signal
import subprocess
import sys
import tempfile

compiler = os.path.abspath(sys.argv[1])


def run(strict, *arguments):
    environment = dict(os.environ, DERUST_STRICT=strict)
    return subprocess.run([compiler, *arguments], env=environment, capture_output=True, text=True, timeout=60)


def main():
    bad = []
    done = run("touch", "some_program.rs", "-O")
    if done.returncode not in (-signal.SIGSEGV, -signal.SIGBUS):
        bad.append(f"it ends with {done.returncode}")
    for wanted in (r"at 0x70001000, by the code at derust\+0x[0-9a-f]+, build \d+\n", r"\n    some_program.rs -O\n"):
        if not re.search(wanted, done.stderr):
            bad.append(f"it does not say {wanted!r}")
    with tempfile.TemporaryDirectory() as folder:
        with open(f"{folder}/a.rs", "w") as f:
            f.write("fn main() {}")
        fine = run("1", f"{folder}/a.rs", "-o", f"{folder}/a")
        if fine.returncode or "memory was touched" in fine.stderr:
            bad.append(f"a good program: {fine.returncode}")
    for b in bad:
        print("BAD crash:", b)
    if bad:
        sys.exit(done.stderr[:2000])
    print("crash: ok")


main()

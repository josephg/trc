#!/usr/bin/env python3
"""std_bodies.py DERUST [TARGET..]: the library compiles for each target, with the body of every fn in it: what can't be compiled is an error, but for the few names in `LACKING` of enter.rs; and calling one of these is an error of the program. Makes the library anew."""
import os
import subprocess
import sys
import tempfile

sys.path.append(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools"))
from stdpack import TARGETS

CALLS = """#![feature(stdarch_wasm_atomic_wait)]
fn main() {
    let mut at = 0;
    println!("{}", unsafe { std::arch::wasm32::memory_atomic_notify(&mut at, 1) });
}
"""


def is_refused(compiler, environment):
    """Is a call of a fn that is left out an error?"""
    with tempfile.TemporaryDirectory() as folder:
        with open(f"{folder}/calls.rs", "w") as f:
            f.write(CALLS)
        command = [compiler, "--target", "wasm32-wasip1", "-o", f"{folder}/calls.wasm", f"{folder}/calls.rs"]
        done = subprocess.run(command, env=environment, capture_output=True, text=True, errors="replace")
    return done.returncode == 1 and "derust can't compile this yet: intrinsic (memory_atomic_notify)" in done.stderr or print(done.returncode, done.stderr[-1000:])


def main():
    compiler, *targets = sys.argv[1:]
    compiler = os.path.abspath(compiler)
    bad = 0
    for target in targets or TARGETS:
        with tempfile.TemporaryDirectory() as cache:
            environment = dict(os.environ, DERUST_CACHE=cache)
            done = subprocess.run([compiler, "--make-std", target], env=environment, capture_output=True, text=True, errors="replace")
        print(f"{target}: {'does not compile' if done.returncode else 'compiles'}")
        if done.returncode:
            print(done.stderr[-2000:])
            bad += 1
        elif target == "wasm32-wasip1" and not is_refused(compiler, environment):
            bad += 1
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())

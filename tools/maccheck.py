#!/usr/bin/env python3
"""What a batch must pass on this Mac, besides tools/check.sh on Linux: real crates with their trees, and four fuzzers.

    tools/maccheck.py [TREE]      default: this worktree; about ten minutes

Builds the compiler of TREE and prints one line for each step, and more only for one that fails.
The images of the library go to a folder of their own, which is removed at the end.
"""
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time

import batch
import rustversion  # rustc of the version that we follow

SEED = str(int(time.time()) // 3600)


def steps(compiler):
    return [
        ("trees of real crates", ["python3", "tools/realcrates.py", compiler, "--trees", "-j", "4"], False),
        ("tests of real crates", ["python3", "tools/cratetests.py", compiler, "--quick", "-j", "4"], False),
        ("latefuzz -g", ["python3", "tools/latefuzz.py", compiler, "-j", "4", "-n", "100", "-s", SEED, "-g"], True),
        ("simdfuzz", ["python3", "tools/simdfuzz.py", "--cc", compiler, "-n", "1500", "-s", "1"], True),
        ("placefuzz", ["python3", "tools/placefuzz.py", "--cc", compiler, "-j", "4", "-n", "150", "-s", SEED], True),
    ]


def run_step(name, command, tree, environment):
    started = time.time()
    done = subprocess.run(batch.in_slot(command), cwd=tree, env=environment, text=True, errors="replace",
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    lines = done.stdout.strip().splitlines() or ["no output"]
    passed = done.returncode == 0
    print(f"{'ok' if passed else 'FAILED'}: {name}, {time.time() - started:.0f} s: {lines[-1][:200]}", flush=True)
    if not passed:
        print(f"    {batch.how_it_ended(done.returncode)}")
        print("\n".join("    " + x[:200] for x in lines[-15:]))
    return passed


def main():
    # So that the images are removed if tools/landing.py stops this.
    signal.signal(signal.SIGTERM, lambda *_: sys.exit("stopped"))
    tree = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else batch.git("rev-parse", "--show-toplevel")
    compiler = os.path.join(tree, "core/target/release/derust")
    images = tempfile.mkdtemp(prefix="maccheck.", dir=batch.STATE_DIR)
    own_images = dict(os.environ, DERUST_CACHE=images)
    try:
        build = ["cargo", "build", "--release", "--offline", "--manifest-path", "core/Cargo.toml"]
        if not run_step("build", build, tree, os.environ) or not run_step("images", [compiler, "--make-std"], tree, own_images):
            return 1
        results = [run_step(name, command, tree, own_images if own else os.environ) for name, command, own in steps(compiler)]
        return 0 if all(results) else 1
    finally:
        shutil.rmtree(images)


if __name__ == "__main__":
    sys.exit(main())

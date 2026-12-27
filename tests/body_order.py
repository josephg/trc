#!/usr/bin/env python3
"""A program must not depend on which body the compiler read after which, nor on how many threads did.

    tests/body_order.py COMPILER [FILE..]

Compiles each file (default: run_bugs, run_surface and core) in the ways below. All programs must be the same, byte for byte.
One that was compiled with `-Z body-order=alone` is right whatever a body leaves behind for the next: each is read with nothing
known of any other. So this finds with one thread, each time, what else goes wrong in one compilation of a hundred.
"""
import glob
import hashlib
import os
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FOLDERS = ["run_bugs", "run_surface", "core"]
WAYS = [
    ["-j1", "-Z", "body-order=alone"],
    ["-j1"],
    ["-j1", "-Z", "body-order=back"],
    ["-j1", "-Z", "body-order=1"],
    ["-j1", "-Z", "body-order=2"],
    ["-j8", "-Z", "body-order=3"],
    ["-j3"],
    ["-j8"],
]
SECONDS = 60


def calls_in_bodies(count):
    """A program with many calls of macros in bodies. Where their expansions are depends on the threads, and where the calls
    are is written in them: these numbers were once read as names, so that a fn that nobody calls was called now and then."""
    fns = "\n".join(
        f"impl S {{ fn quiet{i}(&self) -> u32 {{ {i} }} }}\nitem! {{ fn nobody{i}() {{ block! {{ {'S.quiet%d(); ' % i * 20} }} }} }}"
        for i in range(count)
    )
    return f"""#![allow(dead_code)]
struct S;
macro_rules! block {{ ($($t:tt)*) => {{{{ #[allow(unused)] struct Mark; $($t)* }}}} }}
macro_rules! item {{ ($($t:tt)*) => {{ $($t)* }} }}
{fns}
fn main() {{ println!("{{}}", S.quiet1()); }}
"""


def flags_of(file):
    """What the comments at the head of the file ask for."""
    flags = []
    with open(file) as f:
        for line in f:
            if line.startswith("// flags:"):
                flags += line.removeprefix("// flags:").split()
            elif line.startswith("// edition:"):
                flags += ["--edition", line.split()[2]]
            elif not line.startswith("//"):
                return flags
    return flags


def program(compiler, way, file, out):
    """The hash of the program, or None and what the compiler says."""
    command = [compiler, *way, *flags_of(file), file, "-o", out]
    env = dict(os.environ, RUSTC_BOOTSTRAP="1")
    done = subprocess.run(command, cwd=ROOT, env=env, capture_output=True, text=True, errors="replace", timeout=SECONDS)
    if done.returncode != 0:
        return None, done.stderr
    with open(out, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest(), ""


def compare(compiler, file):
    """What is wrong with this file, or None."""
    with tempfile.TemporaryDirectory() as folder:
        # The name of the program is in it.
        out = f"{folder}/program"
        right, said = program(compiler, WAYS[0], file, out)
        if right is None:
            return f"does not compile: {said[:300]}"
        for way in WAYS[1:]:
            os.remove(out)
            made, said = program(compiler, way, file, out)
            if made != right:
                return f"{' '.join(way)}: {said[:300] or 'another program'}"
    return None


def main():
    compiler = os.path.abspath(sys.argv[1])
    files = sys.argv[2:] or sorted(x for folder in FOLDERS for x in glob.glob(f"{ROOT}/tests/{folder}/*.rs"))
    with tempfile.TemporaryDirectory() as folder, ThreadPoolExecutor(int(os.environ.get("JOBS", "4"))) as pool:
        files.append(f"{folder}/calls_in_bodies.rs")
        with open(files[-1], "w") as f:
            f.write(calls_in_bodies(200))
        wrong = [(file, w) for file, w in zip(files, pool.map(lambda x: compare(compiler, x), files)) if w]
    for file, what in wrong:
        print(f"FAIL {os.path.relpath(file, ROOT)}: {what}")
    print(f"the same program in {len(WAYS)} ways: {len(files) - len(wrong)} of {len(files)}")
    sys.exit(bool(wrong) or not files)


if __name__ == "__main__":
    main()

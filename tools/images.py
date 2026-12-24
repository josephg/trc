#!/usr/bin/env python3
"""Has a compiler make its images of the real library, before tests want them.

    tools/images.py COMPILER [OPTION..]      the options also go to COMPILER, such as --rust-src DIRECTORY

An image has 200 MB and takes seconds. Tests may neither write so much nor run so long: without the images each of them
would try to make one and be killed, on Linux with a dump of its memory. Call this without any limit, first of all.
"""
import os
import subprocess
import sys
import tempfile

WASM = "wasm32-wasip1"
OPTIMISATIONS = [[], ["-O"], ["-O", "-C", "debug-assertions=on"], ["-C", "opt=-all"], ["-C", "overflow-checks=off"]]
PROGRAM = "fn main() {}\n"
MACRO_CRATE = "extern crate proc_macro;\n#[proc_macro]\npub fn m(a: proc_macro::TokenStream) -> proc_macro::TokenStream { a }\n"


def kinds(targets):
    """[(options, source)] for every kind of program that needs images that the others do not."""
    result = [(o, PROGRAM) for o in OPTIMISATIONS]
    result += [(["-C", "panic=abort"], PROGRAM), (["--test"], ""), (["--crate-type", "proc-macro"], MACRO_CRATE)]
    result += [(["--target", WASM, *o], PROGRAM) for o in OPTIMISATIONS]
    result += [(["--target", WASM, "--test"], "")]
    result += [(["--target", t, *o], PROGRAM) for t in targets if t != WASM for o in ([], ["-O"])]
    return result


def make(compiler, more):
    """None, or what went wrong."""
    targets = subprocess.run([compiler, "--print", "target-list"], capture_output=True, text=True).stdout.split()
    with tempfile.TemporaryDirectory() as folder:
        source = os.path.join(folder, "a.rs")
        for options, text in kinds(targets):
            with open(source, "w") as f:
                f.write(text)
            command = [compiler, "--std", "real", *more, *options, source, "-o", os.path.join(folder, "a")]
            done = subprocess.run(command, capture_output=True, text=True, errors="replace", timeout=300)
            if done.returncode != 0:
                return f"options {options}: exit {done.returncode}\n{done.stderr[-3000:]}"
    return None


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    wrong = make(sys.argv[1], sys.argv[2:])
    if wrong:
        sys.exit(f"THE IMAGES OF THE REAL LIBRARY FAIL, {wrong}")


if __name__ == "__main__":
    main()

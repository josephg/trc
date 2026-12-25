#!/usr/bin/env python3
"""tests/stdin.py COMPILER [-v]: the program comes through standard input (`-`), from somebody who writes slowly.

A build script that asks whether something compiles writes to a pipe and takes an error there for its own end (rustix), so
the compiler must have read all of it before it ends, as rustc has, whatever it finds: only wrong options come before. The programs are larger than a pipe.
"""
import os
import resource
import subprocess
import sys
import tempfile
import time

GOOD = "fn main() {}\n"
FILLING = "// nothing of interest in this line, which only makes the text longer than a pipe\n" * 4000
# name, options, what the text begins with, exit code or None for any, must all of it be read
CASES = [
    ("good", ["--emit=metadata", "--crate-type=lib"], "pub fn f() {}\n", 0, True),
    ("a program", [], GOOD, 0, True),
    ("cannot be read as tokens", [], "fn main() { let x = '; }\n", 1, True),
    ("cannot be parsed", [], "fn main( {\n", 1, True),
    ("does not compile", [], "fn main() { let x: u8 = \"\"; }\n", 1, True),
    ("compile_error", [], "compile_error!(\"no\");\n", 1, True),
    ("an unstable feature", [], "#![feature(never_type)] fn main() {}\n", None, True),
    ("a crate that is missing", [], "extern crate nowhere; fn main() {}\n", 1, True),
    ("no library at that place", ["--extern", "gone=/nowhere/libgone.rlib"], "extern crate gone; fn main() {}\n", 1, True),
    ("a library that is none", ["--extern", "junk={dir}/libjunk.rlib"], "extern crate junk; fn main() {}\n", 1, True),
    ("no such file to write", ["-o", "/nowhere/x"], GOOD, 1, True),
    ("no such target", ["--target", "pdp11-unknown-none"], GOOD, 1, True),
    ("no such option", ["--nonsense"], GOOD, 1, False),
    ("no such codegen option", ["-C", "nonsense=1"], GOOD, 1, False),
    ("no such edition", ["--edition", "1999"], GOOD, 1, False),
    ("no such crate type", ["--crate-type", "nonsense"], GOOD, 1, False),
    ("no such lint level", ["--cap-lints", "nonsense"], GOOD, 1, False),
    ("no such emit", ["--emit", "nonsense"], GOOD, 1, False),
    ("print cfg", ["--print", "cfg"], GOOD, 0, True),
    ("print crate-name", ["--print", "crate-name"], GOOD, 0, True),
    ("print sysroot", ["--print", "sysroot"], GOOD, 0, True),
    ("version", ["-vV"], GOOD, 0, False),
    ("two files", ["other.rs"], GOOD, 1, False),
]


def limit():
    resource.setrlimit(resource.RLIMIT_CPU, (20, 20))


def write_slowly(pipe, text):
    """How much of the text the other side let us write."""
    data, done = text.encode(), 0
    try:
        for size in (0, 10, len(data) // 2, len(data)):
            time.sleep(0.1)
            while done < size:
                done += os.write(pipe.fileno(), data[done:min(size, done + 4096)])
        pipe.close()
    except BrokenPipeError:
        return False
    return True


def run(compiler, options, text, directory):
    options = [o.replace("{dir}", directory) for o in options]
    if "-o" not in options:
        options += ["-o", os.path.join(directory, "out")]
    with open(os.path.join(directory, "messages"), "w+") as messages:
        child = subprocess.Popen([compiler, *options, "-"], cwd=directory, stdin=subprocess.PIPE, stdout=messages,
                                 stderr=messages, preexec_fn=limit, bufsize=0)
        whole = write_slowly(child.stdin, text + FILLING)
        code = child.wait()
        messages.seek(0)
        return code, whole, messages.read()


def main():
    compiler, verbose = os.path.abspath(sys.argv[1]) if "/" in sys.argv[1] else sys.argv[1], "-v" in sys.argv
    bad = 0
    for name, options, text, want, all_read in CASES:
        with tempfile.TemporaryDirectory(prefix="stdin") as directory:
            with open(os.path.join(directory, "libjunk.rlib"), "w") as f:
                f.write("junk")
            code, whole, said = run(compiler, options, text, directory)
        wrong = want is not None and code != want or all_read and not whole
        bad += wrong
        if wrong or verbose:
            said = said.strip().split("\n")[0][:110]
            print("FAIL" if wrong else "ok  ", f"{name}: exit {code}, {'all' if whole else 'not all'} read: {said}")
    print("standard input:", f"{bad} bad" if bad else "ok")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())

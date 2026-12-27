#!/usr/bin/env python3
"""crash.py COMPILER : no crash of the compiler is silent. One that touches memory that is not there says where in its code that was, what it compiled, and still ends by the
signal. One that panics says the place and ends with 70, also where somebody catches the panic, as the lints do, and without any variable in the environment that asks for
strictness. If the program has errors, these are told, the code is 1, and one more line tells of the crash."""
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
        caught = run("crash:lints", f"{folder}/a.rs", "-o", f"{folder}/caught")
        if caught.returncode != 70 or not re.search(r"error: internal compiler error: as asked for, in lints, at src/internal.rs:\d+:\d+, build", caught.stderr):
            bad.append(f"a crash in a lint: {caught.returncode} {caught.stderr[:500]}")
        if os.path.exists(f"{folder}/caught"):
            bad.append("a crash in a lint leaves a program")
        # Many bodies, so that several threads check them. With errors in types too, those are looked for in a go of its own.
        many = "".join(f"fn f{i}(x: u32) -> u32 {{ x + {i} }}\n" for i in range(20000))
        with open(f"{folder}/many.rs", "w") as f:
            f.write(many + "fn main() {}")
        done = run("crash:a thread beside the first", f"{folder}/many.rs", "-j8", "-o", f"{folder}/many")
        if done.returncode != 70 or not re.search(r"in a thread beside the first, at src/internal.rs:\d+:\d+, build", done.stderr):
            bad.append(f"a crash in another thread: {done.returncode} {done.stderr[:500]}")
        with open(f"{folder}/b.rs", "w") as f:
            f.write(many + "struct A(Missing);\nstruct B(Absent);\nfn main() {}")
        for place in ("lenient", "a thread beside the first"):
            for form in (["-j1"], ["-j8"], ["-j8", "--error-format=json"]):
                if place != "lenient" and "-j1" in form:
                    continue
                wrong = run(f"crash:{place}", f"{folder}/b.rs", "-o", f"{folder}/b", *form)
                crash = re.search(rf"the compiler crashed while it looked for other errors: as asked for, in {place}, at src/internal.rs:\d+:\d+, build \d+", wrong.stderr)
                told = ["Missing" in wrong.stderr, "Absent" in wrong.stderr, bool(crash)]
                if wrong.returncode != 1 or not all(told):
                    bad.append(f"a crash beside errors, in {place}, {' '.join(form)}: {wrong.returncode} {told} {wrong.stderr[:500]}")
        lost = run("crash:uncaught", f"{folder}/b.rs", "-o", f"{folder}/b")
        if lost.returncode != 1 or lost.stderr.count("caught by nobody, at src/internal.rs:") != 1 or "Missing" not in lost.stderr:
            bad.append(f"a crash beside errors that nobody catches: {lost.returncode} {lost.stderr[:500]}")
        full = run("crash:stack", f"{folder}/b.rs", "-o", f"{folder}/b")
        if full.returncode != 1 or not re.search(r"Missing(.|\n)*other errors: the stack is full, build \d+", full.stderr):
            bad.append(f"a full stack beside errors: {full.returncode} {full.stderr[:500]}")
    for b in bad:
        print("BAD crash:", b)
    if bad:
        sys.exit(done.stderr[:2000])
    print("crash: ok")


main()

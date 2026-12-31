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
        # A body that core/src/verify.rs finds to be wrong. Beside an error of the program the code is that of the program.
        os.environ["VERIFY"] = "1"
        wrong = run("wrong:a body", f"{folder}/a.rs", "-o", f"{folder}/wrong")
        if wrong.returncode != 70 or not re.search(r"^error: internal compiler error: a body is wrong .*as asked for", wrong.stderr, re.M):
            bad.append(f"a wrong body: {wrong.returncode} {wrong.stderr[:500]}")
        with open(f"{folder}/b.rs", "w") as f:
            f.write("fn main() {} fn f() -> u8 { 'a' }")
        both = run("wrong:a body", f"{folder}/b.rs", "-o", f"{folder}/wrong")
        if both.returncode != 1 or "mismatched types" not in both.stderr:
            bad.append(f"a wrong body and an error: {both.returncode} {both.stderr[:500]}")
        del os.environ["VERIFY"]
        # Many bodies, so that several threads check them.
        many = "".join(f"fn f{i}(x: u32) -> u32 {{ x + {i} }}\n" for i in range(20000))
        with open(f"{folder}/many.rs", "w") as f:
            f.write(many + "fn main() {}")
        done = run("crash:a thread beside the first", f"{folder}/many.rs", "-j8", "-o", f"{folder}/many")
        if done.returncode != 70 or not re.search(r"in a thread beside the first, at src/internal.rs:\d+:\d+, build", done.stderr):
            bad.append(f"a crash in another thread: {done.returncode} {done.stderr[:500]}")
    for b in bad:
        print("BAD crash:", b)
    if bad:
        sys.exit(done.stderr[:2000])
    print("crash: ok")


main()

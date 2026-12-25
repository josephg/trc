#!/usr/bin/env python3
"""owntests.py NEW [OLD] : what rustc NEW says of our own tests: programs must compile, and those that are to be rejected must be.

    tools/owntests.py 1.101.0 1.100.1     only the tests of which OLD says something else, if it is installed

NEW and OLD are versions that rustup has. All that tools/check.py compares with rustc is looked at, without making or running programs.
tools/newrust.py calls this for a new version: quick.py would not notice, as only tests that are new or changed meet rustc there."""
import os
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

import check
import rustversion

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JOBS = 6
# Long names of types go to files beside the output, of one test 1.8 GB.
LIMITED = ["sh", "-c", 'ulimit -t 20 -f 100000; exec "$@"', "sh"]
LINUX = "x86_64-unknown-linux-gnu"


def said_in(text, name):
    """The options that a test asks for in lines like `// flags: -O`."""
    return [word for line in re.findall(rf"^// {name}: (.*)", text, re.M) for word in line.split()]


def options(test, text, rejected):
    if rejected:
        return ["--edition", "2021", *said_in(text, "rustc"), *said_in(text, "flags")]
    edition = said_in(text, "edition") or ["2021"]
    target = ["--target", LINUX] if test.startswith("tests/run_linux/") else []
    return ["--edition", edition[0], *said_in(text, "flags"), *target]


def compile(version, main, more, emit):
    """(exit code, what it says)"""
    environment = dict(os.environ, RUSTC_ICE="0", RUSTC_BOOTSTRAP="1")
    with tempfile.TemporaryDirectory() as folder:
        command = ["rustc", f"+{version}", "-A", "warnings", *more, f"--emit={emit}", main, "-o", f"{folder}/out"]
        done = subprocess.run(LIMITED + command, cwd=ROOT, env=environment, capture_output=True, text=True, errors="replace")
    return done.returncode, done.stderr


def fault(version, test, rejected):
    """What is wrong with the test for that rustc, or nothing."""
    main = f"{test}/main.rs" if os.path.isdir(os.path.join(ROOT, test)) else test
    with open(os.path.join(ROOT, main), errors="replace") as f:
        more = options(test, f.read(), rejected)
    code, said = compile(version, main, more, "metadata")
    if rejected and code == 0:  # some errors come only with the code
        code, said = compile(version, main, more, "obj")
    if code not in (0, 1):
        return f"rustc ends with {code}"
    if rejected:
        return "is accepted" if code == 0 else ""
    first = re.search(r"^error.*", said, re.M)
    return f"is rejected: {first[0] if first else said[:200]}" if code else ""


def crate_faults(version):
    """The same for programs of several crates: tests/crates.py takes rustc as well."""
    found = {}
    for folder in ("tests/crates", "tests/crates_err"):
        environment = dict(os.environ, RUSTUP_TOOLCHAIN=version)
        done = subprocess.run([sys.executable, "tests/crates.py", folder, "rustc", "-j", str(JOBS)], cwd=ROOT, env=environment, capture_output=True, text=True)
        for name, what in re.findall(r"^BAD (\S+) (.*)", done.stdout, re.M):
            found[f"{folder}/{name}"] = what
        if done.returncode and not found:
            found[folder] = done.stderr.strip()[-300:]
    return found


def lists():
    """[(test, whether it is to be rejected)]"""
    os.chdir(ROOT)
    tests = check.Tests()
    good = [t for t in tests.all if not t.startswith(("target/", "tests/run_freebsd/"))] + check.files("tests/realstd/*.rs", "tests/unwind/*.rs")
    return [(t, False) for t in good] + [(t, True) for t in tests.rejects]


def differences(new, old=None):
    """({test: what rustc `new` says}, number of tests)"""
    compare = old if old and rustversion.toolchain(old) else None
    tests = lists()

    def one(entry):
        what = fault(new, *entry)
        return "" if what and compare and fault(compare, *entry) == what else what

    with ThreadPoolExecutor(JOBS) as pool:
        found = {test: what for (test, _), what in zip(tests, pool.map(one, tests)) if what}
    crates = crate_faults(new)
    known = crate_faults(compare) if crates and compare else {}
    found.update({test: what for test, what in crates.items() if known.get(test) != what})
    return found, len(tests)


def main():
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    found, number = differences(*sys.argv[1:])
    for test, what in found.items():
        print(f"{test} {what[:250]}")
    print(f"{number} tests and those of several crates, {len(found)} differ")
    sys.exit(bool(found))


if __name__ == "__main__":
    main()

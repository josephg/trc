#!/usr/bin/env python3
"""tests/polonius.py COMPILER: the programs of tests/polonius are accepted with `-Zpolonius=next` and run, and rejected without it.

The first line of each has the error that rustc 1.100.1 tells. `rustc +nightly -Zpolonius=next` accepts them all.
"""
import os
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "tools"))
import borrowcheck  # noqa: E402


def run(*command):
    environment = {**os.environ, "RUSTC_BOOTSTRAP": "1"}
    return subprocess.run([str(c) for c in command], capture_output=True, text=True, timeout=60, env=environment)


def failure(compiler, source, program):
    """What is wrong with the verdicts on `source`, or None."""
    error = source.read_text().split("\n")[0].removeprefix("// ")
    built = run(compiler, "-Zpolonius=next", source, "-o", program)
    if built.returncode != 0:
        return "rejected: " + built.stderr.strip()
    ran = run(program)
    if ran.returncode != 0:
        return f"exit {ran.returncode}: {ran.stderr.strip()}"
    strict = run(compiler, source, "-o", program)
    if strict.returncode != 1 or error not in strict.stderr:
        return f"not rejected without it with `{error}`: exit {strict.returncode} {strict.stderr.strip()}"
    return None


def main():
    borrowcheck.or_not_run()
    compiler = Path(sys.argv[1]).resolve()
    failed = False
    with tempfile.TemporaryDirectory() as folder:
        for source in sorted(Path(__file__).with_name("polonius").glob("*.rs")):
            problem = failure(compiler, source, Path(folder) / "program")
            print(f"FAIL {source.name}: {problem}" if problem else f"ok {source.name}")
            failed |= problem is not None
    sys.exit(failed)


main()

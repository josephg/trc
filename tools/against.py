#!/usr/bin/env python3
"""What a change does to rustc's tests/ui: which tests are newly refused, accepted or crash, and which messages are nearer to rustc's or farther from them.

    tools/against.py [OURS THEIRS]     two compilers; default: $DERUST and $THEIRS. Ends with 3 if a test got worse

By the queue, against the commit of main that the branch stands on:

    q test --build iter --build THEIRS=$(git merge-base main HEAD):iter -- tools/against.py
"""
import os
import re
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JOBS = os.environ.get("CORES", "8")
LISTS = re.compile(r"^(worse|better) than the baseline: |^messages less like rustc's: ")


def run_tests(compiler, folder, tests, *more):
    """What tools/upstream.py says, which compares with the results in `folder`/baseline or, with --update, writes them there."""
    work = tempfile.mkdtemp(dir=folder)
    command = [sys.executable, "-W", "ignore", f"{ROOT}/tools/upstream.py", "--cc", os.path.abspath(compiler), "--suite", "ui", "--rust", tests,
               "-j", JOBS, "--tmp", work, "--baseline", f"{folder}/baseline", *more]
    environment = {**os.environ, "UPSTREAM_LOG": f"{folder}/runs.tsv", "UPSTREAM_COMMIT": "- - -"}
    done = subprocess.run(command, env=environment, stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace")
    if done.returncode != 0:
        sys.exit(f"{done.stdout[-3000:]}{done.stderr[-3000:]}\nagainst.py: the tests did not run to their end")
    return done.stdout


def main():
    ours, theirs = sys.argv[1:] or (os.environ["DERUST"], os.environ["THEIRS"])
    tests = subprocess.run([sys.executable, f"{ROOT}/tools/rusttests.py"], stdout=subprocess.PIPE, text=True, check=True).stdout.strip()
    with tempfile.TemporaryDirectory() as folder:
        os.mkdir(f"{folder}/baseline")
        run_tests(theirs, folder, tests, "--update")
        said = run_tests(ours, folder, tests).splitlines()
    print(*(row for row in said if row.startswith("  messages of ")), sep="\n")
    begins = next((i for i, row in enumerate(said) if LISTS.match(row)), None)
    if begins is None:
        sys.exit("\n".join([*said[-20:], "against.py: nothing was compared"]))
    print(*said[begins:], sep="\n")
    return 3 if any(re.match(r"worse than the baseline: [1-9]", row) for row in said) else 0


if __name__ == "__main__":
    sys.exit(main())

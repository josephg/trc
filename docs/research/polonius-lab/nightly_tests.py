#!/usr/bin/python3
"""nightly_tests.py RUST COMMIT OUT : from the checkout RUST, which is only read: tests/ui/nll, tests/ui/borrowck and all other tests that name Polonius, as of COMMIT and of 1.100.1.
Tests that were changed since 1.100.1 come twice; the old text has `-old` in its name."""
import os, subprocess, sys

DIRS = ("tests/ui/nll/", "tests/ui/borrowck/")


def git(rust, *args):
    return subprocess.run(["git", "-C", rust, *args], capture_output=True, check=False).stdout


def tests(rust, commit):
    """Path and hash of the text."""
    found = {}
    named = {l.split(":", 1)[1] for l in git(rust, "grep", "-il", "polonius", commit, "--", "tests/ui").decode().splitlines()}
    for line in git(rust, "ls-tree", "-r", commit, "tests/ui").decode().splitlines():
        meta, path = line.split("\t")
        if path.endswith(".rs") and "/auxiliary/" not in path and (path.startswith(DIRS) or path in named):
            found[path] = meta.split()[2]
    return found


def main():
    rust, commit, out = sys.argv[1:]
    new, old = tests(rust, commit), tests(rust, "1.100.1")
    wanted = {p: h for p, h in new.items()}
    wanted.update({p[:-3] + "-old.rs": h for p, h in old.items() if new.get(p) != h})
    for path, blob in wanted.items():
        to = f"{out}/{path.removeprefix('tests/ui/')}"
        os.makedirs(os.path.dirname(to), exist_ok=True)
        with open(to, "wb") as f:
            f.write(git(rust, "cat-file", "blob", blob))
    print(len(new), "tests at", commit, "and", len(wanted) - len(new), "older texts")


main()

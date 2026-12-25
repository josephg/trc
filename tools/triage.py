#!/usr/bin/env python3
"""Which of rustc's tests that do not pass matter, and why the others do not: tests/upstream/triage.txt.

    tools/triage.py                     counts by cause, tests without a verdict, verdicts of tests that pass now
    tools/triage.py --line              the same in one line
    tools/triage.py --cause NAME        the tests of one cause, with what derust said if RESULTS is given
    tools/triage.py --update            writes the file again: tests that pass now go, new ones come under `new`
    tools/triage.py --move CAUSE TEST.. puts tests under another cause, which must be in the file

RESULTS, the first argument, is what tools/upstream.py writes with --json; without it the baseline in tests/upstream is read.

The file has a section for each cause: a line `[VERDICT CAUSE] why`, then the tests, one line for each folder.
VERDICT is `fix` (to be done), `later` (relevant, but something else comes first) or `ignore` (not for us).
Ignored tests are not in the total: 100 % means finished (user, 2026-12-26). So `ignore` is only for what derust is never to do, not for what is hard.
"""
import argparse
import collections
import json
import os
import re
import sys

import upstream

FOLDER = os.path.join(upstream.ROOT, "tests/upstream")
FILE = os.path.join(FOLDER, "triage.txt")
BASELINE = os.path.join(FOLDER, "ui-real.txt")
VERDICTS = ("fix", "later", "ignore")
NEW = "new"
HEAD = "# Why tests of rustc's tests/ui do not pass, and what is to be done: read and kept up to date by tools/triage.py.\n"


class Cause:
    def __init__(self, verdict, name, why):
        self.verdict, self.name, self.why, self.tests = verdict, name, why, set()


# ---- the file ----

def read_file(path):
    """{name: Cause}, in the order of the file."""
    causes, cause = {}, None
    for number, line in enumerate(open(path), 1):
        line = line.rstrip("\n")
        if not line or line.startswith("#"):
            continue
        head = re.fullmatch(r"\[(\S+) (\S+)\] ?(.*)", line)
        if head:
            verdict, name, why = head.groups()
            if verdict not in VERDICTS or name in causes:
                sys.exit(f"{path}:{number}: not a verdict, or a cause that is there already: {line}")
            cause = causes[name] = Cause(verdict, name, why)
            continue
        folder, _, names = line.partition(": ")
        cause.tests.update(names.split() if folder == "." else (f"{folder}/{name}" for name in names.split()))
    return causes


def write_file(path, causes):
    with open(path, "w") as f:
        f.write(HEAD)
        for cause in sorted(causes.values(), key=lambda c: VERDICTS.index(c.verdict)):
            f.write(f"\n[{cause.verdict} {cause.name}] {cause.why}\n")
            folders = collections.defaultdict(list)
            for test in sorted(cause.tests):
                folder, _, name = test.rpartition("/")
                folders[folder or "."].append(name)
            for folder in sorted(folders):
                f.write(f"{folder}: {' '.join(folders[folder])}\n")


# ---- what a run gave ----

def read_results(path):
    """({test: status}, {test: message}) without the tests that are not relevant."""
    if path is None:
        return upstream.baseline_read(BASELINE), {}
    with open(path) as f:
        rows = [row for row in json.load(f)["results"] if row[1] != "skip"]
    return {row[0]: row[1] for row in rows}, {row[0]: row[2] for row in rows}


def share(passed, total):
    return f"{passed} of {total} ({100 * passed / total:.1f}%)"


def share_for_us(passed, relevant):
    """The same from the two counts of tools/upstream.py, which knows nothing of verdicts."""
    ignored = sum(len(cause.tests) for cause in read_file(FILE).values() if cause.verdict == "ignore")
    return share(passed, relevant - ignored)


class State:
    """The verdicts beside the results."""

    def __init__(self, causes, status):
        self.causes, self.status = causes, status
        self.failing = {test for test, result in status.items() if result != "pass"}
        judged = set().union(*(cause.tests for name, cause in causes.items() if name != NEW))
        self.without = self.failing - judged
        self.passing = {test for test in judged if status.get(test) == "pass"}
        self.gone = judged - set(status)

    def failing_with(self, verdict):
        return set().union(*(cause.tests for cause in self.causes.values() if cause.verdict == verdict)) & self.failing

    def shares(self):
        passed = len(self.status) - len(self.failing)
        return share(passed, passed + len(self.failing - self.failing_with("ignore")))

    def line(self):
        counts = ", ".join(f"{len(self.failing_with(verdict))} {verdict}" for verdict in VERDICTS)
        text = f"tests/ui {self.shares()}; {counts}; {len(self.without)} without a verdict"
        return text + (f"; {len(self.passing) + len(self.gone)} verdicts out of date" if self.passing or self.gone else "")


# ---- what it can do ----

def report(state):
    print(state.line())
    for verdict in VERDICTS:
        print(f"\n{verdict}")
        causes = [(len(cause.tests & state.failing), cause) for cause in state.causes.values() if cause.verdict == verdict]
        for count, cause in sorted(causes, key=lambda x: -x[0]):
            print(f"{count:6}  {cause.name:24} {cause.why}")
    for title, tests in (("without a verdict", state.without), ("pass now", state.passing), ("no longer there", state.gone)):
        if tests:
            print(f"\n{title}: " + " ".join(sorted(tests)))


def update(state):
    for cause in state.causes.values():
        cause.tests &= state.failing
    fresh = state.causes.setdefault(NEW, Cause("fix", NEW, "Not looked at yet."))
    fresh.tests = set(state.without)
    if not fresh.tests:
        del state.causes[NEW]


def move(state, name, tests):
    if name not in state.causes:
        sys.exit(f"no such cause: {name}")
    unknown = [test for test in tests if test not in state.failing]
    if unknown:
        sys.exit("these do not fail: " + " ".join(unknown))
    for cause in state.causes.values():
        cause.tests -= set(tests)
    state.causes[name].tests |= set(tests)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("results", nargs="?", metavar="RESULTS")
    parser.add_argument("--line", action="store_true")
    parser.add_argument("--cause", metavar="NAME")
    parser.add_argument("--update", action="store_true")
    parser.add_argument("--move", nargs="+", metavar=("CAUSE", "TEST"))
    args = parser.parse_args()

    status, messages = read_results(args.results)
    state = State(read_file(FILE), status)
    if args.move:
        move(state, args.move[0], args.move[1:])
    if args.update:
        update(state)
    if args.move or args.update:
        write_file(FILE, state.causes)
        state = State(read_file(FILE), status)
    if args.cause:
        for test in sorted(state.causes[args.cause].tests):
            print(f"{status.get(test, 'gone'):13} {test}  {messages.get(test, '')[:160]}")
    elif args.line:
        print(state.line())
    else:
        report(state)


if __name__ == "__main__":
    main()

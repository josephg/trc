#!/usr/bin/env python3
"""tools/scoreboard.py [COMMIT..] : measures commits of main for the scoreboard, ~/src/derust-results/scoreboard/index.html; default: main.

The queue calls this by itself for the newest commit of origin/main when there is room (measure.sh beside it), and tools/land.sh after a landing. It puts a job into the queue for each tool below, with the compiler of COMMIT and the tests of this work tree, but
not where the tests of the landing have measured the same already. The jobs go after all that agents wait for.
What a tool counts is said where it calls `scores.tell`. There a measure that was started and gave no number is a 0; commits
that nobody measured are "not measured"."""
import json
import os
import subprocess
import sys

Q = os.environ.get("Q", os.path.expanduser("~/src/derust/queue/bin/q"))
DATA = os.path.expanduser("~/src/derust-results/scoreboard/data.jsonl")
# (measures, options of the queue, command)
TOOLS = [
    (["ui", "ui-valid", "ui-refused"], "--cores 6 --limit 90m", "UPSTREAM_COMMIT='- - -' UPSTREAM_LOG=$TMPDIR/log python3 -W ignore tools/upstream.py --cc $DERUST --suite ui --rust $(python3 tools/rusttests.py) -j $CORES"),
    (["own"], "--cores 4 --limit 10m", "python3 tests/lowering.py $DERUST"),
    (["borrowck-wrong", "borrowck-valid"], "--cores 4 --limit 20m", "python3 tests/borrowck.py $DERUST"),
    (["crates"], "--cores 4 --limit 10m", "python3 tools/realcrates.py $DERUST -j $CORES"),
    (["trees"], "--cores 4 --limit 20m", "python3 tools/realcrates.py $DERUST --trees -j $CORES"),
    (["crate-tests"], "--cores 6 --limit 30m", "python3 tools/cratetests.py $DERUST --sample -j $CORES"),
    # On leaf the folder of the projects is mostly taken by somebody who works with it.
    (["apps"], "--cores 6 --limit 60m --on simbox", "APPS=/scratch/derust/apps python3 tools/apps.py run $DERUST --sample -j 3"),
]


def is_open(machine):
    """Does the queue give jobs to it now? What needs a machine that is away is left out, and so "not measured"."""
    lines = subprocess.run([Q, "list"], capture_output=True, text=True, check=True).stdout.splitlines()
    return any(line.split()[:2] == [machine, "open,"] for line in lines)


def main():
    known = set()
    if os.path.exists(DATA):
        with open(DATA) as f:
            known = {(x["commit"], x["measure"]) for x in map(json.loads, f)}
    for name in sys.argv[1:] or ["main"]:
        commit = subprocess.run(["git", "rev-parse", "--verify", f"{name}^{{commit}}"], capture_output=True, text=True, check=True).stdout.strip()
        for measures, options, command in TOOLS:
            if all((commit, x) in known for x in measures):
                continue
            if "--on simbox" in options and not is_open("simbox"):
                print(f"left out, as simbox is away: {measures[0]}")
                continue
            # A tool may end with an error because something is worse than a list says. Here it has done its work if it has told a score.
            command = f"{command}; test -s $Q_SCORES"
            subprocess.run([Q, "test", "--detach", "--last", "--again", "--as", "scoreboard", "--name", f"scoreboard {measures[0]}", "--build", f"{commit}:iter", *options.split(), "--", command], check=True)


if __name__ == "__main__":
    main()

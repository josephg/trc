#!/usr/bin/env python3
"""tools/scoreboard.py [COMMIT..] : measures commits of main for the scoreboard, ~/src/derust-results/scoreboard/index.html; default: main.

tools/land.sh calls this after each landing. It puts a job into the queue for each tool below, with the compiler of COMMIT and the tests of this work tree, but
not where the tests of the landing have measured the same already. The jobs are short ones, so that a landing that comes next need not wait long.
What a tool counts is said where it calls `scores.tell`. A measure that is missing for a commit of main is a 0 there."""
import json
import os
import subprocess
import sys

Q = os.environ.get("Q", os.path.expanduser("~/src/derust/queue/bin/q"))
DATA = os.path.expanduser("~/src/derust-results/scoreboard/data.jsonl")
# (measures, options of the queue, command)
TOOLS = [
    (["ui", "ui-valid", "ui-refused"], "--cores 6 --limit 20m", "UPSTREAM_COMMIT='- - -' UPSTREAM_LOG=$TMPDIR/log python3 -W ignore tools/upstream.py --cc $DERUST --suite ui --rust $(python3 tools/rusttests.py) -j $CORES"),
    (["own"], "--cores 4 --limit 10m", "python3 tests/lowering.py $DERUST"),
    (["crates"], "--cores 4 --limit 10m", "python3 tools/realcrates.py $DERUST -j $CORES"),
    (["trees"], "--cores 4 --limit 20m", "python3 tools/realcrates.py $DERUST --trees -j $CORES"),
    (["crate-tests"], "--cores 6 --limit 30m", "python3 tools/cratetests.py $DERUST --sample -j $CORES"),
    (["apps"], "--cores 6 --limit 60m", "APPS=/scratch/derust/apps python3 tools/apps.py run $DERUST --sample -j 3"),
]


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
            # A tool may end with an error because something is worse than a list says. Here it has done its work if it has told a score.
            command = f"{command}; test -s $Q_SCORES"
            subprocess.run([Q, "test", "--detach", "--again", "--as", "scoreboard", "--name", f"scoreboard {measures[0]}", "--build", f"{commit}:iter", *options.split(), "--", command], check=True)


if __name__ == "__main__":
    main()

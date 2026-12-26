#!/usr/bin/env python3
"""Hands a finished branch over for the next batch. The only way into a batch: a branch that is not handed over is a draft.

    tools/ready.py check NAME "TEXT"   tests HEAD and puts it on the list as NAME; TEXT becomes the merge commit
    tools/ready.py list                what is waiting

Start `check` ONCE in the background, as the last thing you do: it does all that a branch must pass, and ends with a
report of a few lines. It runs tools/quick.py and rustc's tests/ui at the same time on the test machine, asks whether the
branch merges with main, and whether a change of the compiler has a test (else say why with --no-test "REASON").
If HEAD moves later, the list still has the commit that was tested; run it again for the new one, with the same NAME.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import time

import batch
from batch import Failed, git

LIST_DIR = os.path.join(batch.STATE_DIR, "ready")


class Branch:
    """What batch.run_ui_tests wants to know: a worktree, and where its output goes."""

    def __init__(self, tree, name):
        self.tree, self.name = tree, name

    def file(self, kind):
        return os.path.join(LIST_DIR, f"{self.name}.{kind}")


# ---- the list ----

def entry_file(name):
    return os.path.join(LIST_DIR, f"{name}.json")


def entries():
    """Everything that was handed over and is in no batch yet, oldest first."""
    found = []
    for file in os.listdir(LIST_DIR) if os.path.isdir(LIST_DIR) else []:
        if file.endswith(".json"):
            with open(os.path.join(LIST_DIR, file)) as f:
                found.append(json.load(f))
    newest = [b.branch for b in batch.open_batches()][-1:] or ["main"]
    return sorted((e for e in found if not batch.is_ancestor(e["commit"], newest[0])), key=lambda e: e["time"])


def hand_over(name, commit, text, facts):
    # The ref keeps the commit alive even if the branch is rebased.
    git("update-ref", f"refs/ready/{name}", commit, cwd=batch.ROOT)
    entry = {"name": name, "commit": commit, "text": text, "time": time.time(), **facts}
    with open(entry_file(name), "w") as f:
        json.dump(entry, f, indent=1)


def show_list(_):
    waiting = entries()
    for e in waiting:
        print(f"{e['name']:16} {e['commit']}  {e['ui']}, quick {e['quick']}{'  NO TEST: ' + e['no_test'] if e['no_test'] else ''}")
        print(f"{'':16} {e['text'][:140]}")
        if e["worse"]:
            print(f"{'':16} {e['worse'][:600]}")
    if not waiting:
        print("nothing is waiting")


# ---- what a branch must pass ----

def changes(tree):
    base = git("merge-base", "main", "HEAD", cwd=tree)
    return git("diff", "--name-only", base, "HEAD", cwd=tree).splitlines()


def conflicts_with_main(tree):
    """The files in which a merge with main would conflict."""
    done = subprocess.run(["git", "merge-tree", "--write-tree", "--name-only", "main", "HEAD"],
                          cwd=tree, capture_output=True, text=True)
    return [] if done.returncode == 0 else done.stdout.split("\n\n")[0].splitlines()[1:]


def problems_before(tree, no_test):
    found = []
    if git("status", "--porcelain", "--untracked-files=no", cwd=tree):
        found.append("there are changes that are not committed")
    if batch.lacks_test(changes(tree)) and not no_test:
        found.append('the compiler is changed, but nothing in tests/: add a test, or --no-test "REASON"')
    files = conflicts_with_main(tree)
    if files:
        found.append("conflicts with main, merge main first: " + ", ".join(files))
    return found


def start_quick(branch, commit):
    out = open(branch.file("quick.txt"), "w")
    return subprocess.Popen(["python3", "tools/quick.py", commit], cwd=branch.tree, stdout=out, stderr=subprocess.STDOUT)


def read(path):
    with open(path, errors="replace") as f:
        return f.read()


def check(args):
    tree = git("rev-parse", "--show-toplevel")
    problems = problems_before(tree, args.no_test)
    if problems:
        raise Failed("not ready:\n  " + "\n  ".join(problems))
    os.makedirs(LIST_DIR, exist_ok=True)
    branch = Branch(tree, args.name)
    commit = git("rev-parse", "--short=8", "HEAD", cwd=tree)

    quick = start_quick(branch, commit)
    batch.run_ui_tests(branch)
    ended_well = quick.wait() == 0
    quick_text = read(branch.file("quick.txt"))
    ui = batch.ui_result(branch)
    worse = batch.worse_than_baseline(branch)
    steps = re.search(r"quick: (\d+ of \d+)", quick_text)
    quick_passed = ended_well and steps is not None  # a script that does nothing ends well too
    facts = {"ui": ui, "quick": steps[1] if steps else "no result", "no_test": args.no_test,
             "worse": f"{worse}\n{args.accept_worse}" if worse else ""}

    print(f"{args.name} {commit}: tests/ui {ui or 'NO RESULT'}, quick {facts['quick']}")
    print(batch.messages_result(branch))
    if quick_passed and ui and (args.accept_worse or not worse):
        hand_over(args.name, commit, args.text, facts)
        print("READY: it is on the list for the next batch")
        return
    if worse:
        print(f"worse than the baseline in tests/ui:\n{worse[:2000]}")
    if not ui:
        print("the end of " + branch.file(batch.UI) + ":\n" + read(branch.file(batch.UI))[-800:])
    if not quick_passed:
        print("quick.py:\n" + quick_text[-3000:])
    print("NOT READY")
    sys.exit(1)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(required=True)
    checking = commands.add_parser("check")
    checking.add_argument("name", help="short, always the same for one line of work")
    checking.add_argument("text", help="of the merge commit")
    checking.add_argument("--no-test", default="", metavar="REASON", help="why a change of the compiler needs no test")
    checking.add_argument("--accept-worse", default="", metavar="REASON", help="why it is right that tests of rustc got worse")
    checking.set_defaults(function=check)
    commands.add_parser("list").set_defaults(function=show_list)
    args = parser.parse_args()
    try:
        args.function(args)
    except Failed as problem:
        sys.exit(f"ready.py: {problem}")


if __name__ == "__main__":
    main()

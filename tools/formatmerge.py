#!/usr/bin/env python3
"""Merges main into a branch from before the day when the compiler's code was formatted.

    cd WORKTREE_OF_THE_BRANCH; python3 /path/to/main/tools/formatmerge.py [MAIN]

Plain git would find a conflict in every fn that the branch has touched. So this merges in three steps, each a commit:
1. what main was just before the formatting, as always. Conflicts there are real: resolve them, commit, start this again;
2. the formatting. Here the branch differs from main only by its own changes, so the right result is known: the files that it
   has changed, formatted as they are, and the others as main has them;
3. the rest of main, as always.
The commits of the branch stay what they are. The worktree has to be clean.
"""
import argparse
import concurrent.futures
import os
import subprocess
import sys

import format

LIST = ".git-blame-ignore-revs"  # names the commit of the formatting


def git(*words, check=True):
    done = subprocess.run(["git", *words], capture_output=True, text=True)
    if check and done.returncode != 0:
        sys.exit(f"formatmerge.py: git {' '.join(words)[:200]}\n{done.stdout}{done.stderr}")
    return done.stdout.strip() if check else done


def contains(commit, older):
    return git("merge-base", "--is-ancestor", older, commit, check=False).returncode == 0


def merge(commit, what):
    if contains("HEAD", commit):
        return
    done = git("merge", "--no-edit", "-m", f"Merge {what}", commit, check=False)
    if done.returncode != 0:
        sys.exit(f"{done.stdout}{done.stderr}\nformatmerge.py: resolve this merge of {what}, commit it and start me again")
    print(f"merged {what}")


def format_as_is(path):
    with open(path) as f:
        text = f.read()
    with open(path, "w") as f:
        f.write(format.formatted(text, path))


def merge_formatting(before, formatted):
    """HEAD contains `before`, the commit that `formatted` was made from."""
    changed = [x for x in git("diff", "--name-only", "--no-renames", before, "HEAD", "--", "core").splitlines() if format.is_ours(x)]
    git("merge", "--no-commit", "--no-ff", "-m", "Merge the formatting of the compiler's code", formatted, check=False)
    # What git made of the files of the branch does not matter.
    there = [x for x in changed if git("cat-file", "-e", f"HEAD:{x}", check=False).returncode == 0]
    gone = [x for x in changed if x not in there]
    if there:
        git("checkout", "HEAD", "--", *there)
        with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
            list(pool.map(format_as_is, there))
        git("add", "--", *there)
    if gone:
        git("rm", "-q", "--ignore-unmatch", "--", *gone)
    if conflicts := git("diff", "--name-only", "--diff-filter=U"):
        sys.exit(f"{conflicts}\nformatmerge.py: resolve the conflicts in these files, `git add`, `git commit`, and start me again")
    git("commit", "-q", "--no-edit")
    print(f"merged the formatting; {len(there)} files of the branch were formatted")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("main", nargs="?", default="main")
    args = parser.parse_args()
    os.chdir(git("rev-parse", "--show-toplevel"))
    if git("status", "--porcelain", "--untracked-files=no") or git("rev-parse", "-q", "--verify", "MERGE_HEAD", check=False).returncode == 0:
        sys.exit("formatmerge.py: commit first what is changed here")
    listed = git("show", f"{args.main}:{LIST}", check=False)
    formatted = [x.split()[0] for x in listed.stdout.splitlines() if x.strip() and not x.startswith("#")]
    if not formatted:
        sys.exit(f"formatmerge.py: {args.main} is not formatted yet")
    if not contains("HEAD", formatted[0]):
        before = git("rev-parse", f"{formatted[0]}^1")
        merge(before, "main from before the formatting")
        merge_formatting(before, formatted[0])
    merge(git("rev-parse", args.main), args.main)


if __name__ == "__main__":
    main()

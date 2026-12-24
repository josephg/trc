#!/usr/bin/env python3
"""Resolves merge conflicts in long lines that are lists: `mod a; mod b;` and `field: value, field: value,`.

    tools/mergelists.py FILE...          files that `git merge` left in conflict; they are rewritten

Two branches that each add an entry to such a line are in conflict for git, though both entries are wanted. Here
each entry counts as a line of its own while the files are merged, and what both sides added is kept. All other
conflicts stay in the file with git's marks, to be resolved by hand; the exit code is 1 if there are any.
"""
import os
import re
import subprocess
import sys
import tempfile

LIST = re.compile(r"mod \w+; mod |\s+(pub )?\w+: ")
LONG = 200
# Ends an entry that is not the last of its line. It appears in no source.
JOIN = "\x1e"
CONFLICT = re.compile(r"<<<<<<< ours\n(.*?)=======\n(.*?)>>>>>>> theirs\n", re.S)


def split(text):
    """Every entry of a list on a line of its own."""
    lines = []
    for line in text.splitlines(keepends=True):
        if len(line) > LONG and LIST.match(line):
            line = re.sub(r"([,;] )", rf"\1{JOIN}\n", line)
        lines.append(line)
    return "".join(lines)


def is_list(side):
    return all(line.endswith(JOIN) for line in side.splitlines() if line != "")


def keep_both(conflict):
    """Both sides, if all in it are entries of lists; otherwise the conflict as it is."""
    ours, theirs = conflict[1], conflict[2]
    if JOIN in ours + theirs and is_list(ours) and is_list(theirs):
        return ours + theirs
    return conflict[0]


def merge(base, ours, theirs):
    """The merged text, and how many conflicts are left."""
    with tempfile.TemporaryDirectory() as folder:
        paths = []
        for name, text in [("ours", ours), ("base", base), ("theirs", theirs)]:
            paths.append(os.path.join(folder, name))
            with open(paths[-1], "w") as f:
                f.write(split(text))
        command = ["git", "merge-file", "-p", "-L", "ours", "-L", "base", "-L", "theirs", *paths]
        merged = subprocess.run(command, capture_output=True, text=True).stdout
    merged = CONFLICT.sub(keep_both, merged)
    return merged.replace(JOIN + "\n", ""), len(CONFLICT.findall(merged))


def version(stage, path):
    """The file as the ancestor (1), our side (2) or their side (3) has it."""
    return subprocess.run(["git", "show", f":{stage}:./{path}"], capture_output=True, text=True, check=True).stdout


def main():
    if len(sys.argv) < 2 or sys.argv[1].startswith("-"):
        print(__doc__)
        return 2
    left = 0
    for path in sys.argv[1:]:
        text, conflicts = merge(version(1, path), version(2, path), version(3, path))
        with open(path, "w") as f:
            f.write(text)
        print(f"{path}: {conflicts} conflicts left")
        left += conflicts
    return 1 if left else 0


if __name__ == "__main__":
    sys.exit(main())

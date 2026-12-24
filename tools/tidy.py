#!/usr/bin/env python3
"""Removes from a test machine what our tools built there some time ago and can build again: compilers and builds of old commits.

    tools/tidy.py          says what it would remove on leaf (DERUST_HOST: another machine)
    tools/tidy.py --go     removes it

Only what has the name and the contents that our tools give goes, and nothing that a running program uses. Copies of the source stay.
"""
import argparse
import os
import re
import shutil
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.expanduser("~/src/derust/target")
KEEP = ("fdc9bf8b83c8",)  # tools/creep.sh compares with it
SOURCE = {"baseline", "bench", "core", "docs", "experiments", "tests", "tools", "target", ".cargo", ".gitignore", "README.md", "CLAUDE.md"}
COMPILER = re.compile(r"derust-[0-9a-f]{7,12}")
BUILD = re.compile(r"[0-9a-f]{12}(-pgo[-0-9a-zA-Z.,+=]*)?")
IMAGE = re.compile(r"derust-(core|std)-[0-9a-f]{16}-[-a-z0-9_]+(\.img)?")


def files_in_use():
    """Programs that run, and the folders they run in."""
    used = set()
    for process in filter(str.isdigit, os.listdir("/proc")):
        for link in ("exe", "cwd"):
            try:
                used.add(os.readlink(f"/proc/{process}/{link}"))
            except OSError:  # it ended, or belongs to somebody else
                pass
    return used


class Tidy:
    def __init__(self, hours):
        self.limit = time.time() - hours * 3600
        self.used = files_in_use()

    def old(self, folder):
        """What is in `folder` since before the limit and not in use."""
        parent = os.path.join(ROOT, folder)
        for name in sorted(os.listdir(parent)) if os.path.isdir(parent) else []:
            path = os.path.join(parent, name)
            used = any(u == path or u.startswith(path + "/") for u in self.used)
            if not used and not os.path.islink(path) and os.path.getmtime(path) < self.limit:
                yield name, path

    def compilers(self):
        """Those of tools/upstream.py."""
        return [path for name, path in self.old("upstream/bin") if COMPILER.fullmatch(name) and os.path.isfile(path)]

    def builds(self):
        """Those of tools/leaf.sh: a commit and what was made of it."""
        found = []
        for name, path in self.old("builds"):
            if BUILD.fullmatch(name) and not name.startswith(KEEP) and os.path.isdir(path):
                more = set(os.listdir(path)) - SOURCE - {"derust-pgo"}
                if all(IMAGE.fullmatch(x) for x in more):
                    found.append(path)
        return found

    def checks(self):
        """What cargo built in the copies of the source that the checks run in."""
        found = []
        for _, path in self.old("check"):
            build = os.path.join(path, "core", "target")
            links = os.path.islink(os.path.join(path, "core")) or os.path.islink(build)
            if os.path.isdir(build) and not links and set(os.listdir(path)) <= SOURCE:
                found.append(build)
        return found


def remove(path):
    if os.path.isdir(path):
        shutil.rmtree(path)
    else:
        os.remove(path)


def tidy(args):
    work = Tidy(args.hours)
    kinds = {"compilers": work.compilers(), "builds": work.builds(), "builds in copies": work.checks()}
    for kind, paths in kinds.items():
        print(f"{len(paths):4} {kind}")
    if args.go:
        with ThreadPoolExecutor(8) as pool:
            list(pool.map(remove, [path for paths in kinds.values() for path in paths]))
    print(f"{shutil.disk_usage(ROOT).free >> 30} GB free")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--go", action="store_true", help="remove it")
    parser.add_argument("--hours", type=int, default=12, help="how old it must be (default: 12)")
    parser.add_argument("--here", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.here:
        return tidy(args)
    host = os.environ.get("DERUST_HOST", "leaf")
    call = ["ssh", host, "nice", "python3", "-", "--here", "--hours", str(args.hours), *(["--go"] if args.go else [])]
    with open(__file__) as script:
        sys.exit(subprocess.run(call, stdin=script).returncode)


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Removes from a test machine what our tools built there some time ago and can build again: compilers and builds of old commits, and temporary files that nobody took away.

    tools/tidy.py          says what it would remove on leaf (DERUST_HOST: another machine)
    tools/tidy.py --go     removes it

Only what has the name and the contents that our tools give goes, and nothing that a running program uses. Copies of the source stay.
Of ~/src/derust/target/tmp, on simbox in memory, all goes in which nothing is newer; the largest are named, with their sizes.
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
SHOWN = 20  # so many temporary ones are named
SOURCE = {"baseline", "bench", "core", "docs", "experiments", "tests", "tools", "target", ".cargo", ".gitignore", "README.md", "CLAUDE.md"}
COMPILER = re.compile(r"derust-[0-9a-f]{7,12}")
BUILD = re.compile(r"[0-9a-f]{12}(-pgo[-0-9a-zA-Z.,+=]*)?")
PGO = re.compile(r"[0-9a-f]{12}-[0-9a-f]{8}")
IMAGE = re.compile(r"derust-(core|std)-[0-9a-f]{16}-[-a-z0-9_]+(\.img)?")


def links_of(process):
    """The program of a process, the folder it runs in and its open files."""
    folder = f"/proc/{process}"
    try:
        links = ["exe", "cwd", *(f"fd/{number}" for number in os.listdir(f"{folder}/fd"))]
    except OSError:  # it ended, or belongs to somebody else
        return
    for link in links:
        try:
            yield os.readlink(f"{folder}/{link}")
        except OSError:
            pass


def files_in_use():
    return {path for process in filter(str.isdigit, os.listdir("/proc")) for path in links_of(process)}


def changed(path):
    """When. What another job has just removed is new, so that nobody touches it."""
    try:
        return os.path.getmtime(path)
    except FileNotFoundError:
        return time.time()


def measure(path):
    """The size of a file or of all in a folder, and when the newest of it was changed. Links are not followed."""
    paths = [path]
    if os.path.isdir(path) and not os.path.islink(path):
        paths += [os.path.join(folder, name) for folder, folders, files in os.walk(path) for name in folders + files]
    found = [os.lstat(p) for p in paths]
    return sum(s.st_blocks * 512 for s in found), max(s.st_mtime for s in found)


class Tidy:
    def __init__(self, hours):
        self.limit = time.time() - hours * 3600
        self.used = files_in_use()

    def old(self, folder):
        """What is in `folder` since before the limit and not in use."""
        parent = os.path.realpath(os.path.join(ROOT, folder))
        for name in sorted(os.listdir(parent)) if os.path.isdir(parent) else []:
            path = os.path.join(parent, name)
            used = any(u == path or u.startswith(path + "/") for u in self.used)
            if not used and not os.path.islink(path) and changed(path) < self.limit:
                yield name, path

    def temporary(self):
        """What lies in the folder for temporary files, as (size, path), the largest first."""
        found = []
        for _, path in self.old("tmp"):
            try:
                size, newest = measure(path)
            except OSError:  # somebody is at work in it
                continue
            if newest < self.limit:
                found.append((size, path))
        return sorted(found, reverse=True)

    def compilers(self):
        """Those of tools/upstream.py."""
        return [path for name, path in self.old("upstream/bin") if COMPILER.fullmatch(name) and os.path.isfile(path)]

    def builds(self):
        """Those of tools/leaf.sh: a commit and what was made of it."""
        found = []
        for name, path in self.old("builds"):
            if BUILD.fullmatch(name) and os.path.isdir(path):
                more = set(os.listdir(path)) - SOURCE - {"derust-pgo"}
                if all(IMAGE.fullmatch(x) for x in more):
                    found.append(path)
        return found

    def profiles(self):
        """Where tools/pgo.sh worked for tools/leaf.sh and was killed, or did not clean up yet. The logs beside these folders stay."""
        return [path for name, path in self.old("builds/work-pgo") if PGO.fullmatch(name) and os.path.isdir(path)]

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
    temporary = work.temporary()
    kinds = {"compilers": work.compilers(), "builds": work.builds(), "folders of builds with profiles": work.profiles(), "builds in copies": work.checks(), "temporary files and folders": [path for _, path in temporary]}
    for kind, paths in kinds.items():
        print(f"{len(paths):4} {kind}")
    for size, path in temporary[:SHOWN]:
        print(f"{size >> 20:9} MB {path}")
    if temporary:
        print(f"{sum(size for size, _ in temporary) >> 20:9} MB in all of the temporary ones")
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
        code = subprocess.run(call, stdin=script).returncode
    if code == 255:  # of ssh itself: the user has the machine, or it is off
        print(f"{host} does not answer: nothing to tidy")
        code = 0
    sys.exit(code)


if __name__ == "__main__":
    main()

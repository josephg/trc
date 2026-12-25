#!/usr/bin/env python3
"""Removes old builds of ours from this Mac: what cargo built, and images of the library, in our own work folders.

    tools/macspace.py              says what it would remove
    tools/macspace.py --go         removes it
    tools/macspace.py --hours 48   only what was neither changed nor read for so long (default: 12, or 5 if less than 40 GB are free)

It looks only into the worktrees of agents, the trees of batches, and the folder "scratch" of target/batch/local.json;
and into the user's cache of derust, where images go that nobody has used for two hours.
Only two things are removed, which are made again when they are needed: folders with cargo's CACHEDIR.TAG,
and images of the library (derust-std-.., derust-core-..). Sources, results and everything else stay.
"""
import argparse
import os
import shutil
import time

import batch
import tidy

CARGO_TAG = "CACHEDIR.TAG"
SHOWN = 12
PLENTY = 40 << 30
USERS_CACHE = os.path.expanduser("~/Library/Caches/derust")
CACHE_HOURS = 2


def places():
    found = [os.path.join(batch.ROOT, ".claude/worktrees"), batch.STATE_DIR, batch.local("scratch")]
    return [p for p in found if p and os.path.isdir(p)]


def is_cargo_build(folder, names):
    if CARGO_TAG not in names:
        return False
    with open(os.path.join(folder, CARGO_TAG), errors="replace") as f:
        return "created by cargo" in f.read()


def builds_below(top):
    """Folders that cargo made, and images, without looking into them. Links are not followed."""
    for folder, folders, files in os.walk(top):
        if is_cargo_build(folder, files):
            folders.clear()
            yield folder
            continue
        images = [name for name in folders + files if tidy.IMAGE.fullmatch(name)]
        yield from (os.path.join(folder, name) for name in images)
        folders[:] = [name for name in folders if name not in images]


def size_and_last_use(path):
    paths = [path]
    if os.path.isdir(path):
        paths += [os.path.join(folder, name) for folder, _, files in os.walk(path) for name in files]
    found = [os.lstat(p) for p in paths]
    return sum(s.st_blocks * 512 for s in found), max(max(s.st_mtime, s.st_atime) for s in found)


def images_in(cache):
    names = os.listdir(cache) if os.path.isdir(cache) else []
    return [os.path.join(cache, name) for name in names if tidy.IMAGE.fullmatch(name)]


def unused(paths, hours):
    """Those of `paths` that were neither changed nor read for so long, with their sizes."""
    limit = time.time() - hours * 3600
    for path in paths:
        try:
            size, used = size_and_last_use(path)
        except OSError:  # somebody is at work in it
            continue
        if used < limit and not os.path.islink(path):
            yield size, path


def old_builds(hours):
    for top in places():
        yield from unused(builds_below(top), hours)
    yield from unused(images_in(USERS_CACHE), CACHE_HOURS)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--go", action="store_true", help="remove it")
    parser.add_argument("--hours", type=int, default=12 if shutil.disk_usage(batch.ROOT).free > PLENTY else 5)
    args = parser.parse_args()
    found = sorted(old_builds(args.hours), reverse=True)
    for size, path in found[:SHOWN]:
        print(f"{size >> 20:8} MB {path}")
    if args.go:
        for _, path in found:
            tidy.remove(path)
    total = sum(size for size, _ in found) >> 30
    print(f"{'removed' if args.go else 'could remove'} {len(found)} old builds, {total} GB; {shutil.disk_usage(batch.ROOT).free >> 30} GB free")


if __name__ == "__main__":
    main()

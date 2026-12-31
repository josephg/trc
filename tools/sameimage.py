#!/usr/bin/env python3
"""sameimage.py COMPILER FILE.. [-- FLAG..]

Makes the images of the library several times, with 1, 3 and 8 threads, and checks that each program has the same bytes with each of them, with `-g` too.
Those made with one thread must have the same bytes themselves. The others may still differ: threads number types and instances as they come. Nothing
of that may show in a program."""
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

THREADS = ["1", "1", "3", "8", "8"]
# At once.
JOBS = 4


def make_images(compiler, directory, threads):
    """A copy of the compiler with images of its own, which its first program makes. Returns how to call it."""
    os.makedirs(directory)
    copy = os.path.join(directory, "derust")
    shutil.copy(compiler, copy)
    env = dict(os.environ, DERUST_CACHE=directory, STD_THREADS=threads)
    first = os.path.join(directory, "first.rs")
    with open(first, "w") as f:
        f.write("fn main() {}\n")
    for flags in [], ["-O"]:
        subprocess.run([copy, first, "-o", os.path.join(directory, "first"), *flags], env=env, check=True, capture_output=True, timeout=300)
    return copy, env


# Where the head of an image has the time of its file.
TIME = slice(1008, 1016)


def images_of(directory):
    """The hash of each image in it but for its time, by its name."""
    found = {}
    for folder, _, files in os.walk(directory):
        for name in files:
            path = os.path.join(folder, name)
            with open(path, "rb") as f:
                content = bytearray(f.read())
            if content.startswith(b"derust 1"):
                content[TIME] = bytes(8)
                found[os.path.relpath(path, directory)] = hashlib.sha256(content).hexdigest()
    return found


def digest(image, number, program, flags):
    """What the compiler makes of the program with this image: a hash, or its message."""
    compiler, env = image
    out = os.path.join(env["DERUST_CACHE"], f"out{number}")
    done = subprocess.run([compiler, program, "-o", out, *flags], env=env, capture_output=True, timeout=100)
    if done.returncode:
        return f"exit {done.returncode}: {done.stderr.decode(errors='replace')[:150]}"
    with open(out, "rb") as f:
        result = hashlib.sha256(f.read()).hexdigest()
    os.unlink(out)
    return result


def main():
    arguments = sys.argv[1:]
    extra = []
    if "--" in arguments:
        i = arguments.index("--")
        arguments, extra = arguments[:i], arguments[i + 1:]
    compiler, *programs = arguments
    cases = [(program, flags + extra) for program in programs for flags in ([], ["-g"], ["-O", "-g"])]
    bad = 0
    with tempfile.TemporaryDirectory() as directory, ThreadPoolExecutor(JOBS) as pool:
        images = [make_images(compiler, os.path.join(directory, str(i)), n) for i, n in enumerate(THREADS)]

        first, second = (images_of(os.path.join(directory, str(i))) for i, n in enumerate(THREADS) if n == "1")
        if not first:
            sys.exit("no images were made")
        for name in sorted(first.keys() | second.keys()):
            if first.get(name) != second.get(name):
                bad += 1
                print(f"DIFFERENT IMAGES with one thread: {name}", flush=True)

        def compare(case):
            number, (program, flags) = case
            return program, flags, [digest(image, number, program, flags) for image in images]

        for program, flags, results in pool.map(compare, enumerate(cases)):
            # One that all reject alike has compared nothing.
            if results[0].startswith("exit") and len(set(results)) == 1:
                bad += 1
                print(f"NOT COMPARED: {program} {' '.join(flags)}: {results[0]}", flush=True)
            elif len(set(results)) > 1:
                bad += 1
                print(f"DIFFERENT {program} {' '.join(flags)}: {results}", flush=True)
    print(f"{len(cases)} cases, {len(THREADS)} images, {bad} different or not compared")
    sys.exit(bad != 0)


main()

#!/usr/bin/env python3
"""imagefuzz.py COMPILER FOLDER MINUTES WORKERS: looks for a program whose bytes depend on the image of the library or on -j.

Each worker makes an image with a random number of threads, compiles the programs with it, with random -j, and compares with the
first result of all. Where one differs, the programs and the image are kept in FOLDER/found. For the test machine, like `race.py`:
what it is for shows once in a thousand images, which are twenty minutes there. `sameimage.py` makes a few for a quick look."""
import concurrent.futures
import glob
import hashlib
import os
import random
import shutil
import subprocess
import sys
import tempfile
import time

PROGRAMS = ["backtrace_lines", "backtrace_names", "panic_parens", "thread_locals"]
OPTIONS = [["-O"], ["-O", "-g"], []]
THREADS = [1, 2, 3, 5, 8, 16, 32]


def run(command, cache, threads):
    env = dict(os.environ, DERUST_CACHE=cache, STD_THREADS=str(threads))
    return subprocess.run(command, env=env, capture_output=True, timeout=600)


def round_of(compiler, folder, seed):
    """All programs with one new image: [(case, digest)], and what was run."""
    dice = random.Random(seed)
    threads = dice.choice(THREADS)
    cache = tempfile.mkdtemp(prefix="image", dir=folder)
    results = []
    for options in OPTIONS:
        for name in PROGRAMS:
            jobs = dice.choice(THREADS)
            output = os.path.join(cache, f"{name}{''.join(options)}")
            done = run([compiler, f"tests/realstd/{name}.rs", "-o", output, *options, "-j", str(jobs)], cache, threads)
            content = done.stderr
            if done.returncode == 0:
                with open(output, "rb") as f:
                    content = f.read()
            results.append(((name, *options), hashlib.sha256(content).hexdigest()[:12], done.returncode, jobs))
    return seed, threads, cache, results


def main():
    compiler, folder, minutes, workers = sys.argv[1], os.path.abspath(sys.argv[2]), float(sys.argv[3]), int(sys.argv[4])
    os.makedirs(os.path.join(folder, "found"), exist_ok=True)
    first = round_of(compiler, folder, 0)
    expected = {case: digest for case, digest, *_ in first[3]}
    print("first", first[3], flush=True)
    ends, rounds, found, seed = time.time() + minutes * 60, 0, 0, 1
    with concurrent.futures.ThreadPoolExecutor(workers) as pool:
        waiting = set()
        while time.time() < ends or waiting:
            while len(waiting) < workers and time.time() < ends:
                waiting.add(pool.submit(round_of, compiler, folder, seed))
                seed += 1
            done, waiting = concurrent.futures.wait(waiting, return_when=concurrent.futures.FIRST_COMPLETED)
            for future in done:
                number, threads, cache, results = future.result()
                rounds += 1
                bad = [r for r in results if expected[r[0]] != r[1]]
                if bad:
                    found += 1
                    print(f"DIFFERENT seed {number}, image by {threads} threads: {bad}", flush=True)
                kept = len(glob.glob(os.path.join(folder, "found", "*")))
                if bad and kept < 6:
                    shutil.move(cache, os.path.join(folder, "found", f"s{number}"))
                else:
                    shutil.rmtree(cache)
    print(f"{rounds} images, {rounds * len(expected)} programs, {found} images that give others")
    sys.exit(found != 0 or not rounds)


main()

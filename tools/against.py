#!/usr/bin/env python3
"""What a commit changes in rustc's tests/ui, against the commit of main that it stands on: which tests are newly refused, accepted or crash, and
which messages are nearer to rustc's or farther from them.

    tools/against.py [COMMIT] [--main REF]     default: HEAD, against its merge-base with main

Both compilers come from tools/built.py. What main says is kept on the machine for tests, by its commit and by the version of these tools, and made
once if it is not there: so nobody has to renew a file, and nobody sees the changes of others.
"""
import argparse
import fcntl
import glob
import hashlib
import os
import re
import shlex
import shutil
import subprocess
import sys

import built
import rusttests

PLACE = "/scratch/derust/against"
STORE = "/scratch/derust/built/upstream"
KEPT = 20
SECONDS = 2400
# What decides how a test is judged. With another version of these the results of main are made anew.
JUDGES = ["tools/upstream.py", "tools/upstream_features.py", "tools/messages.py", "tools/triage.py", "tests/upstream/triage.txt"]
LISTS = re.compile(r"^(worse|better) than the baseline: |^messages less like rustc's: ")


def git(*words):
    return subprocess.run(["git", *words], capture_output=True, text=True, check=True).stdout.strip()


def send_tests():
    """rustc's tests, in a folder on the machine for tests that is named by their version. They are sent once."""
    folder = f"{PLACE}/rustc-{rusttests.VERSION}"
    if subprocess.run(["ssh", built.HOST, f"test -d {folder}"], check=False).returncode != 0:
        here = subprocess.run([sys.executable, "tools/rusttests.py"], capture_output=True, text=True, check=True).stdout.strip()
        new = f"{folder}.new.{os.getpid()}"
        pack = subprocess.Popen(["tar", "c", "-C", here, "."], stdout=subprocess.PIPE, env={**os.environ, "COPYFILE_DISABLE": "1"})
        command = f"mkdir -p {new} && tar x -C {new} 2>/dev/null && {{ test -d {folder} || mv {new} {folder}; }}"
        subprocess.run(["ssh", built.HOST, command], stdin=pack.stdout, check=True)
    return folder


def send_and_run(commit, main):
    os.chdir(git("rev-parse", "--show-toplevel"))
    commit = git("rev-parse", "--short=8", commit + "^{commit}")
    base = git("rev-parse", "--short=8", git("merge-base", main, commit))
    if base == commit:
        sys.exit(f"against.py: {commit} is on {main} already")
    ours, theirs = (built.from_repository(key, "iter") for key in (commit, base))
    place = f"{PLACE}/{commit}-{os.getpid()}"
    archive = subprocess.Popen(["git", "archive", commit, "tools", "tests/upstream", "core/src/lib/std.patch"], stdout=subprocess.PIPE)
    subprocess.run(["ssh", built.HOST, f"mkdir -p {place} && tar x -C {place}"], stdin=archive.stdout, check=True)
    # COMMIT may be older than this file.
    subprocess.run(["scp", "-q", os.path.abspath(__file__), f"{built.HOST}:{place}/tools/"], check=True)
    call = ["python3", "tools/against.py", "--there", ours, theirs, base, send_tests()]
    print(f"{commit} against {base}", flush=True)
    try:
        return subprocess.run(["ssh", built.HOST, f"cd {place} && {shlex.join(call)}"], stdin=subprocess.DEVNULL).returncode
    finally:
        subprocess.run(["ssh", built.HOST, f"rm -r {place}"], check=False)


# ---- on the machine for tests ----

def judges():
    digest = hashlib.sha256()
    for path in JUDGES:
        if os.path.exists(path):
            with open(path, "rb") as f:
                digest.update(f.read())
    return digest.hexdigest()[:8]


def run_tests(compiler, baseline, tests, *more):
    """What tools/upstream.py says."""
    command = [built.BUSY, "timeout", str(SECONDS), "python3", "-W", "ignore", "tools/upstream.py", "--cc", compiler]
    command += ["--suite", "ui", "--rust", tests, "-j", "8", "--tmp", os.path.abspath("run"), "--baseline", baseline, *more]
    cache = "cache-" + hashlib.sha256(compiler.encode()).hexdigest()[:8]
    environment = {"CORES": "8", "TURN_NAME": "tests/ui", **os.environ, "DERUST_CACHE": os.path.abspath(cache)}
    done = subprocess.run(command, env=environment, stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace")
    if done.returncode != 0:
        sys.exit(f"{done.stdout[-3000:]}{done.stderr[-3000:]}\nagainst.py: the tests did not run to their end")
    return done.stdout


def of_main(compiler, base, tests):
    """The folder with what main says."""
    folder = f"{STORE}/{base}-{judges()}"
    os.makedirs(STORE, exist_ok=True)
    with open(f"{STORE}/lock.{os.path.basename(folder)}", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if not os.path.exists(folder):
            new = f"{folder}.new.{os.getpid()}"
            os.makedirs(new)
            run_tests(compiler, new, tests, "--update")
            os.rename(new, folder)
        os.utime(folder)
    old = sorted((d for d in glob.glob(f"{STORE}/*-*") if os.path.isdir(d) and ".new." not in d), key=os.path.getmtime)
    for path in old[:-KEPT]:
        shutil.rmtree(path, ignore_errors=True)
    return folder


def compare(ours, theirs, base, tests):
    said = run_tests(ours, of_main(theirs, base, tests), tests).split("\n")
    print(*(row for row in said if row.startswith("  messages of ")), sep="\n")
    begins = next((i for i, row in enumerate(said) if LISTS.match(row)), len(said))
    print(*said[begins:], sep="\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("commit", nargs="?", default="HEAD")
    parser.add_argument("--main", default="main")
    parser.add_argument("--there", nargs=4, metavar=("OURS", "THEIRS", "BASE", "TESTS"), help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.there:
        compare(*args.there)
    else:
        sys.exit(send_and_run(args.commit, args.main))


if __name__ == "__main__":
    main()

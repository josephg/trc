#!/usr/bin/env python3
"""facts.py [--short] [--data FOLDER] [--seconds N]: the checks of core/facts, which it builds from this tree (core/facts/trial).

A pretended language uses the facts, and a second implementation gives the right answer for the same text from nothing:
    cases      hand-written projects, each also cancelled at every point, and with a panic there
    random     made projects with rows of edits, some cancelled or ended by a panic, with one and with many threads
    mistakes   each of the planted mistakes has to be found
    long       10,000 edits of the compiler's own sources, there and back, on 1 thread and on 4, with the compiler's allocator: as much of
               everything as before, and hardly more memory
    commits    with --data: real commits of public repositories (`data.py` of designs/edits/tuned makes them)
Each says how many builds were compared, and fails below a least number. --short is for landings."""
import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CORE = ROOT / "core"
FACTS = CORE / "facts"


def sources():
    """What build.rs of the trial works out, from the files as they are now."""
    value = 0xCBF29CE484222325
    names = [Path(folder) / file for top in ("../../holding/src", "../src", "src") for folder, _, files in os.walk(FACTS / "trial" / top) for file in files]
    inside = lambda p: Path(os.path.relpath(p, FACTS / "trial"))
    for file in sorted(names, key=lambda p: inside(p).parts):
        for byte in file.read_bytes():
            value = (value ^ byte) * 0x100000001B3 % (1 << 64)
    return f"{value:016x}"


def built():
    """The trial, made from this tree."""
    subprocess.run(["cargo", "build", "--release", "--quiet", "--locked", "-p", "derust-facts-trial"], cwd=CORE, check=True)
    target = Path(os.environ.get("CARGO_TARGET_DIR", CORE / "target"))
    return target / "release" / "derust-facts-trial"


class Trial:
    def __init__(self, program):
        self.program, self.sources, self.faults = program, sources(), 0
        print(f"core/facts, sources {self.sources}", flush=True)

    def run(self, *words, least=0):
        """One command of the trial. `least`: so many builds it has to compare."""
        done = subprocess.run([self.program, *map(str, words)], capture_output=True, text=True, errors="replace")
        lines = done.stdout.strip().split("\n")
        wrong = done.returncode != 0 and f"exit code {done.returncode}: {done.stderr.strip()[-2000:]}"
        if lines[0] != f"sources {self.sources}":
            wrong = f"it was built from other sources: {lines[0]}"
        compared = re.search(r"(\d+) builds compared", lines[-1])
        if least and not wrong and (not compared or int(compared[1]) < least):
            wrong = f"fewer than {least} builds were compared"
        print(*lines[1:], *([f"FAILED {words[0]}: {wrong}"] if wrong else []), sep="\n", flush=True)
        self.faults += bool(wrong)


def own_sources(folder):
    """The compiler's own sources, as a project of the pretended language."""
    shutil.copytree(CORE / "src", folder / "start" / "src")
    (folder / "start" / "lab.plan").write_text("crate derust src/main.rs\n")
    return folder


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--short", action="store_true")
    parser.add_argument("--seconds", type=int, default=300, help="for random projects; with --short there are as many projects on every machine")
    parser.add_argument("--data", type=Path, help="a folder with real commits; each folder in it that has `steps` is taken")
    args = parser.parse_args()
    cores = int(os.environ.get("CORES", 4))
    # That a field which nobody counts does not compile, and that numbers used too long are found.
    subprocess.run(["cargo", "test", "-q", "--locked", "-p", "derust-holding"], cwd=CORE, check=True)
    # What a build does between its rounds, and when the making of a fact panics: small tests with facts made by hand.
    subprocess.run(["cargo", "test", "-q", "--locked", "-p", "derust-facts", "--features", "trial"], cwd=CORE, check=True)
    trial = Trial(built())
    trial.run("cases", least=40_000)
    if args.short:
        # So many projects and not so many seconds, as other steps run beside this one: a full machine does the same, only later.
        trial.run("random", 0, 300, 600, cores, least=10_000)
    else:
        # A slow machine does some 100 builds in a second on each core.
        trial.run("random", 0, 10**7, args.seconds, cores, least=100 * args.seconds * cores)
    trial.run("mistakes", 2_000)
    with tempfile.TemporaryDirectory() as folder:
        own_sources(Path(folder))
        # With several, some free what others made, and each round begins and ends them.
        for threads in (1, 4):
            trial.run("long", folder, 10_000, threads)
    if args.data:
        folders = sorted(steps.parent for steps in args.data.glob("*/steps") if steps.stat().st_size)
        for folder in folders:
            trial.run("commits", folder, least=1_000)
        if not folders:
            print(f"FAILED commits: nothing is in {args.data}")
            trial.faults += 1
    print("core/facts is right" if not trial.faults else f"{trial.faults} checks of core/facts FAILED")
    return trial.faults > 0


if __name__ == "__main__":
    sys.exit(main())

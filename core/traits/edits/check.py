#!/usr/bin/env python3
"""Tests what edits do to the solver's answers, and that what nobody needs any more goes (core/traits/edits).

    core/traits/edits/check.py           random small worlds and the start of a real crate, under a minute: a step of a landing
    core/traits/edits/check.py --long    more of them and 10,000 edits of a real crate, about ten minutes: a step of tools/check.py
    core/traits/edits/check.py --mistakes    every mistake that can be planted is found, half an hour or more. It is no step of
                                         tools/check.py: run it by night, and whenever the solver, its tables or these tests change:
                                         q test --background --limit 90m --data traits -- core/traits/edits/check.py --mistakes

After each build that was not cancelled, all that a body was told, every answer and the number of all entries are compared with
those of a fresh start on the same world, and every count is made again. The real crates are in --data, `out` of the data `traits` of the queue (q test --data traits), by the
traits lab. It fails if anything differs, if fewer builds, results or answers were compared than LEAST says, or if a mistake is not
found that KNOWN does not name.
"""
import argparse
import os
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
CORE = os.path.dirname(os.path.dirname(HERE))
TARGET = os.environ.get("CARGO_TARGET_DIR", f"{CORE}/target")
DATA = os.environ.get("DATA", "/no-data") + "/traits/out"
# At least so many must have been compared by each run.
LEAST = {
    "random": {"builds": 4_000, "ends": 180_000, "answers": 180_000},
    "random, long": {"builds": 100_000, "ends": 4_000_000, "answers": 4_000_000},
    "real": {"builds": 10, "ends": 90_000, "answers": 12_000},
    "10,000 edits": {"builds": 15, "ends": 450_000, "answers": 150_000},
}
# Planted mistakes that these worlds can't show. Each is explained in `trial.rs`.
KNOWN = set()


class Checks:
    def __init__(self, program):
        self.program, self.faults = program, 0

    def fail(self, what):
        print(f"FAILED {what}", flush=True)
        self.faults += 1

    def run(self, name, *args, order=False):
        env = dict(os.environ, **({"IN_ORDER": "1"} if order else {}))
        done = subprocess.run([self.program, *map(str, args)], capture_output=True, text=True, env=env)
        for line in [x for x in done.stdout.splitlines() if "WRONG" in x][:5]:
            print(line[:2000])
        if done.returncode != 0:
            print(done.stdout[-1500:], done.stderr[-1500:])
            self.fail(f"{name}: exit code {done.returncode}")
        return done.stdout

    def compared(self, name, *args, order=False):
        out = self.run(name, *args, order=order)
        lines = [x for x in out.splitlines() if x.startswith("Compared")]
        counts = {k: int(v) for k, v in re.findall(r"(\w+): (\d+)", lines[-1])} if lines else {}
        print(f"{name}: {', '.join(f'{v:,} {k}' for k, v in counts.items())}", flush=True)
        for what, least in LEAST[name].items():
            if counts.get(what, 0) < least:
                self.fail(f"{name}: compared {counts.get(what, 0):,} {what}, at least {least:,} are wanted")
        # A "no" needs one failing part only, and in a ring it varies which is met first. So a "no" may have read other things
        # than after a fresh start; if many have, one has forgotten to say what it read. (With the impls in another order an
        # answer "not decided" differs as well: that is why only runs in order are held to it.)
        if order and counts.get("other_reads", 0) * 10_000 > counts.get("answers", 0):
            self.fail(f"{name}: {counts['other_reads']:,} answers have read other things than after a fresh start")
        # The solver itself hangs on order in few worlds, whose impls overlap. More would hide something.
        if counts.get("by_order", 0) * 1_000 > counts.get("answers", 0):
            self.fail(f"{name}: {counts['by_order']:,} answers are those of a fresh start only in another order")

    def mistakes(self, worlds, data):
        """Each in a process of its own, as many at a time as there are cores to have."""
        names = subprocess.run([self.program, "mistakes"], capture_output=True, text=True, env=dict(os.environ, NAMES="1")).stdout.split()

        def plant(name):
            env = dict(os.environ, ONLY=name)
            return subprocess.run([self.program, "mistakes", str(worlds), *data], capture_output=True, text=True, env=env).stdout

        with ThreadPoolExecutor(int(os.environ.get("CORES", 4))) as pool:
            outputs = dict(zip(names, pool.map(plant, names)))
        for name, out in outputs.items():
            print("\n".join(x[:160] for x in out.splitlines() if x.startswith(("found", "NOT FOUND"))), flush=True)
        missed = {name for name, out in outputs.items() if not out.startswith("found")}
        print(f"{len(names) - len(missed)} of {len(names)} planted mistakes found")
        if missed - KNOWN or len(names) < 38:
            self.fail(f"planted mistakes that nothing shows, or fewer than 38 were planted: {sorted(missed - KNOWN)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--long", action="store_true")
    parser.add_argument("--mistakes", action="store_true")
    parser.add_argument("--data", default=DATA)
    args = parser.parse_args()
    # Not together with anything else: this one has the planted mistakes in it.
    subprocess.run(["cargo", "build", "--profile", "iter", "-q", "--locked", "-p", "derust-traits-edits"], cwd=CORE, check=True)
    checks = Checks(f"{TARGET}/iter/derust-traits-edits")
    if args.mistakes:
        if not os.path.isdir(args.data):
            sys.exit(f"check.py: three of the mistakes show only in real crates, and there is no {args.data}")
        checks.mistakes(700, [args.data, "itertools@0.15.0,tokio@1.54.1,axum@0.8.9"])
        return checks.faults > 0
    checks.compared("random", "random", 0, 400, 12, order=True)
    if args.long:
        checks.compared("random, long", "random", 1_000, 9_000, 14)
        checks.compared("random, long", "random", 10_000, 18_000, 14, order=True)
    if os.path.isdir(args.data):
        checks.compared("real", "real", args.data, "bstr@1.12.1", 200, 20)
        if args.long:
            checks.compared("10,000 edits", "real", args.data, "itertools@0.15.0", 10_000, 500)
    else:
        print(f"NOT RUN: edits of real crates: there is no {args.data}; it needs q test --data traits")
    print("edits are right" if not checks.faults else f"{checks.faults} checks FAILED")
    return checks.faults > 0


if __name__ == "__main__":
    sys.exit(main())

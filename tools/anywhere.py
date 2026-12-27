#!/usr/bin/env python3
"""Which of the machines for tests takes a job: asked when it is started, for it cannot move later.

    tools/anywhere.py [--bench|--first]              prints the name of the machine
    tools/anywhere.py [--bench|--first] [--on NAME [--wait SECONDS]] CMD..        runs CMD here with DERUST_HOST=NAME, for scripts that send their work to that machine

A benchmark (--bench) goes to simbox as long as that answers, so that leaf is there for tests. Its processor is slower and another one: only times
from one machine can be compared, so a comparison is one job, and results name the machine. Tests, builds and landings go to leaf: it is faster, and has
more cores and memory. Only if jobs wait longer than 15 minutes there, and simbox has no benchmark, one goes to simbox.
simbox belongs to somebody who may need it at any time: a job that is lost with it ends with exit code 75 (`LOST`).
ON=NAME (or --on NAME) gives it to one machine: there and nowhere else. If that does not answer, this waits, for ever or --wait SECONDS, and says so.
Whoever goes on with older numbers must name their machine. DERUST_HOST=NAME is the same for scripts; `auto` or nothing asks."""
import argparse
import concurrent.futures
import json
import os
import subprocess
import sys
import time

PORTS = {"leaf": 8123, "simbox": 8124}  # of tools/queueview.py there
SSH = ["ssh", "-o", "ConnectTimeout=3", "-o", "BatchMode=yes", "-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=4"]  # one that is gone is noticed after a minute
LOST = 75
LONG = 15  # minutes in the line of leaf, after which simbox may take a test


def ask(host):
    """What its queue looks like, or None if it does not answer."""
    try:
        done = subprocess.run([*SSH, host, f"curl -sfm 2 http://127.0.0.1:{PORTS[host]}/state"], capture_output=True, text=True, timeout=6, stdin=subprocess.DEVNULL)
        return json.loads(done.stdout) if done.stdout else {} if done.returncode != 255 else None
    except (subprocess.TimeoutExpired, ValueError):
        return None


def wait(state):
    """Minutes that a job has to wait there, as the last ones did that have begun, or as those in line do already."""
    middle = lambda times: sorted(times)[len(times) // 2] / 60 if times else 0
    tests = lambda jobs: [job for job in jobs if job["kind"] in ("busy", "build")]
    begun = sorted(tests(state["running"] + state["done"]), key=lambda job: -job["start"])[:12]
    return max(middle([job["start"] - job["arrived"] for job in begun]), middle([state["now"] - job["arrived"] for job in tests(state["waiting"])]))


def benchmarks(state):
    return sum(job["kind"] == "timing alone" for job in state["running"] + state["waiting"])


def choose(kind="test"):
    """(machine, why). `kind`: test, bench or first."""
    with concurrent.futures.ThreadPoolExecutor() as pool:
        leaf, simbox = pool.map(ask, ("leaf", "simbox"))
    if simbox is None:
        return "leaf", "simbox does not answer"
    if kind == "bench":
        return "simbox", "benchmarks go there as long as it answers"
    if leaf is None:
        return "simbox", "leaf does not answer"
    if not leaf or not simbox:
        return "leaf", "tests belong there; the queues do not say how long they are"
    if kind == "first":
        return "leaf", "a landing goes first in the line there"
    if wait(leaf) <= LONG:
        return "leaf", f"tests belong there; jobs wait {wait(leaf):.0f} min"
    if benchmarks(simbox):
        return "leaf", f"jobs wait {wait(leaf):.0f} min there, but simbox has {benchmarks(simbox)} benchmarks"
    return "simbox", f"jobs wait {wait(leaf):.0f} min on leaf, and simbox has no benchmark"


def wait_for(name, seconds=None):
    """Until that machine answers. After `seconds` this script ends, with the code of a lost job."""
    since, told = time.time(), False
    while subprocess.run([*SSH, name, "true"], stdin=subprocess.DEVNULL, capture_output=True).returncode != 0:
        if seconds is not None and time.time() - since >= seconds:
            print(f"{name} does not answer for {seconds} s, and this was given to it: not run", file=sys.stderr)
            sys.exit(LOST)
        if not told:
            print(f"{name} does not answer, and this was given to it: waiting", file=sys.stderr, flush=True)
            told = True
        time.sleep(min(10, seconds or 10))


def host(kind="test", on=None, wait=None):
    """The machine for this script: as ON or DERUST_HOST say, or chosen; then it says which, and why. `on`, `wait`: what the script was told by options."""
    given = on or os.environ.get("ON")
    if given:
        wait_for(given, wait if wait is not None else int(os.environ["ON_WAIT"]) if os.environ.get("ON_WAIT") else None)
        os.environ.update(ON=given, DERUST_HOST=given)
        return given
    named = os.environ.get("DERUST_HOST", "auto")
    if named != "auto":
        return named
    name, why = choose(kind)
    os.environ["DERUST_HOST"] = name  # what this script calls goes to the same
    print(f"on {name}: {why}", file=sys.stderr, flush=True)
    return name


def ended(code, name):
    """The exit code for the caller of a job over ssh."""
    if code != 255:
        return code
    print(f"LOST: the connection to {name} has ended, and the job with it. Nothing is known of its result; start it again", file=sys.stderr, flush=True)
    return LOST


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    kinds = parser.add_mutually_exclusive_group()
    kinds.add_argument("--bench", dest="kind", action="store_const", const="bench", default="test")
    kinds.add_argument("--first", dest="kind", action="store_const", const="first")
    parser.add_argument("--on", choices=sorted(PORTS))
    parser.add_argument("--wait", type=int, metavar="SECONDS")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    name = host(args.kind, args.on, args.wait)
    if not args.command:
        print(name)
        return 0
    return subprocess.run(args.command, env={**os.environ, "DERUST_HOST": name}).returncode


if __name__ == "__main__":
    sys.exit(main())

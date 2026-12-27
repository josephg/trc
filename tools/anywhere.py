#!/usr/bin/env python3
"""Which of the machines for tests takes a job: asked when it is started, for it cannot move later.

    tools/anywhere.py [--bench|--first]              prints the name of the machine
    tools/anywhere.py [--bench|--first] CMD..        runs CMD here with DERUST_HOST=NAME, for scripts that send their work to that machine

A benchmark (--bench) goes to simbox as long as that answers, so that leaf is there for tests. Its processor is slower and another one: only times
from one machine can be compared, so a comparison is one job, and results name the machine. Tests go to where it is their turn sooner; not to
simbox while a benchmark is there. What lands (--first) goes to leaf, but not into a round of benchmarks.
simbox belongs to somebody who may need it at any time: a job that is lost with it ends with exit code 75 (`LOST`).
DERUST_HOST=leaf or simbox decides it by hand; `auto` or nothing asks. What needs files of one machine must name that."""
import argparse
import concurrent.futures
import json
import os
import subprocess
import sys

PORTS = {"leaf": 8123, "simbox": 8124}  # of tools/queueview.py there
SSH = ["ssh", "-o", "ConnectTimeout=3", "-o", "BatchMode=yes", "-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=4"]  # one that is gone is noticed after a minute
LOST = 75


def ask(host):
    """What its queue looks like, or None if it does not answer."""
    try:
        done = subprocess.run([*SSH, host, f"curl -sfm 2 http://127.0.0.1:{PORTS[host]}/state"], capture_output=True, text=True, timeout=6, stdin=subprocess.DEVNULL)
        return json.loads(done.stdout) if done.stdout else {} if done.returncode != 255 else None
    except (subprocess.TimeoutExpired, ValueError):
        return None


def length(state):
    """How many jobs there are for each core, those at work and those in line."""
    asked = sum(job["cores"] for job in state["running"] + state["waiting"] if job["kind"] != "timing alone")
    return asked / state["cores"]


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
        return "leaf", "the queues do not say how long they are"
    if benchmarks(simbox):
        return "leaf", f"simbox has {benchmarks(simbox)} benchmarks"
    if kind == "first":
        blocked = leaf["title"] in ("Running benchmarks", "Draining for benchmarks")
        return ("simbox", "leaf is at benchmarks") if blocked else ("leaf", "a landing goes first there")
    here, there = length(leaf), length(simbox)
    return ("simbox" if there < here else "leaf"), f"jobs for each core: leaf {here:.1f}, simbox {there:.1f}"


def host(kind="test"):
    """The machine for this script: as DERUST_HOST says, or chosen; then it says which, and why."""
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
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    name = host(args.kind)
    if not args.command:
        print(name)
        return 0
    return subprocess.run(args.command, env={**os.environ, "DERUST_HOST": name}).returncode


if __name__ == "__main__":
    sys.exit(main())

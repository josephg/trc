#!/usr/bin/env python3
"""Sorts what the endless fuzzer found: runs each finding again with the newest compiler.

    tools/fuzzsort.py                   the findings that nobody has sorted yet, on the test machine
    tools/fuzzsort.py --all             all of them again, for instance after a new version has landed
    tools/fuzzsort.py --only layfuzz    only those with this in their name

Every finding is a directory in target/fuzzall/found; the file `log` there has the command that found it. That
command is run again for just the programs that failed, with the fuzzer as it was then, so that the same programs
come out, but with the newest compiler. The verdict is one of:

    open         still wrong
    fuzzer       wrong with the old fuzzer, right with the newest: a false alarm that is mended
    fixed        right now
    unknown      the log cannot be read, the old fuzzer is gone, or the run did not end

It is written to the file `verdict` in the directory, and what is open is listed in groups that look alike.
Nothing is deleted.
"""
import argparse
import collections
import concurrent.futures
import glob
import json
import os
import re
import shlex
import subprocess
import sys
import tempfile

HOST = os.environ.get("DERUST_HOST", "leaf")
REMOTE_ROOT = "src/derust"
SECONDS = 120
MAX_SEEDS = 5
JOBS = 8
FAILED_SEED = re.compile(r"^(?:seed )?(\d{4,})(?:: |, run | \[| \(\S+\): | DIFF| HANG| COMPILE| FAIL)|-s (\d{4,}) \(from|^\S*/m(\d{4,})\.rs: ", re.M)

# The compiler itself or one of the wrappers that fuzzall.py makes.
COMPILER = re.compile(r"/release/derust$|/[or]cc$|/derust-(real|own)$")


class Finding:
    def __init__(self, path):
        self.path = path
        self.name = os.path.basename(path)
        with open(f"{path}/log", errors="replace") as f:
            self.log = f.read()
        lines = self.log.splitlines()
        self.commit = re.match(r"commit (\w+)", lines[0])[1]
        options = re.search(r", compiled with (.*)", lines[0])
        self.options = options[1] if options else ""
        self.command = lines[1].split()
        self.output = "\n".join(lines[2:])

    @property
    def fuzzer(self):
        return re.sub(r"-\d+-[^-]*(-[^-]*)?$", "", self.name)

    def seeds(self):
        """The seeds of the programs that failed, at most a few of them."""
        found = ["".join(groups) for groups in FAILED_SEED.findall(self.output)]
        return list(dict.fromkeys(found))[:MAX_SEEDS]

    def sign(self):
        """The first line that says what was wrong, without what differs from one program to the next."""
        for line in self.output.splitlines():
            if FAILED_SEED.search(line):
                line = re.sub(r"\S*/\S*", "", line)
                line = re.sub(r"b'.*'", "..", line)
                return re.sub(r"\d+", "N", line)[:150]
        return "no line for a single program"

    def save_verdict(self, verdict, commit):
        with open(f"{self.path}/verdict", "w") as f:
            json.dump({"verdict": verdict, "commit": commit}, f)

    def verdict(self):
        try:
            with open(f"{self.path}/verdict") as f:
                return json.load(f)["verdict"]
        except FileNotFoundError:
            return None


def write_wrapper(directory, compiler, options):
    """A compiler that always gets these options, as fuzzall.py makes one."""
    path = f"{directory}/compiler"
    with open(path, "w") as f:
        f.write(f'#!/bin/sh\nexec {shlex.quote(compiler)} {options} "$@"\n')
    os.chmod(path, 0o755)
    return path


def replace_option(command, name, value):
    command[command.index(name) + 1] = value


def takes_options(fuzzer, tools):
    """Some fuzzers choose the options themselves; fuzzall.py lists them in NO_O and gives them none."""
    with open(f"{tools}/fuzzall.py") as f:
        chooses_itself = re.search(r"^NO_O = (.*)", f.read(), re.M)
    return not chooses_itself or f"'{fuzzer}'" not in chooses_itself[1]


def passes(finding, seed, tools, compiler):
    """Runs the command of the finding for one seed. None: it cannot be said."""
    with tempfile.TemporaryDirectory(prefix="fuzzsort-") as directory:
        options = finding.options if takes_options(finding.fuzzer, tools) else ""
        if any(word.endswith("/derust-own") for word in finding.command):
            options = f"--std own {options}"
        if options:
            compiler = write_wrapper(directory, compiler, options)
        command = list(finding.command)
        for i, word in enumerate(command):
            if re.search(r"/tools/\w+\.py$", word):
                command[i] = f"{tools}/{os.path.basename(word)}"
            elif COMPILER.search(word):
                command[i] = compiler
        if compiler not in command:
            return None
        replace_option(command, "-s", seed)
        replace_option(command, "-n", "1")
        if "--tmp" in command:
            os.mkdir(f"{directory}/programs")
            replace_option(command, "--tmp", f"{directory}/programs")
        try:
            done = subprocess.run(command, capture_output=True, text=True, errors="replace", timeout=SECONDS)
        except subprocess.TimeoutExpired:
            return None
    return {0: True, 1: False}.get(done.returncode)


def judge(finding, bin_directory, newest):
    old_tools = f"{bin_directory}/{finding.commit}/tools"
    new_tools = f"{bin_directory}/{newest}/tools"
    compiler = f"{bin_directory}/{newest}/core/target/release/derust"
    seeds = finding.seeds()
    if not seeds or "-n" not in finding.command or not os.path.exists(old_tools):
        return "unknown"
    old = [passes(finding, seed, old_tools, compiler) for seed in seeds]
    if None in old:
        return "unknown"
    if all(old):
        return "fixed"
    failing = [seed for seed, good in zip(seeds, old) if not good]
    new = [passes(finding, seed, new_tools, compiler) for seed in failing]
    return "fuzzer" if all(new) else "open"


def report(findings):
    counts = collections.Counter(f.verdict() for f in findings)
    print(", ".join(f"{n} {verdict}" for verdict, n in counts.most_common()))
    groups = collections.defaultdict(list)
    for finding in findings:
        if finding.verdict() == "open":
            groups[finding.fuzzer, finding.sign()].append(finding)
    for (fuzzer, sign), members in sorted(groups.items(), key=lambda g: -len(g[1])):
        first = members[0]
        print(f"\n{len(members)} x {fuzzer}: {sign}")
        print(f"    seed {first.seeds()[0]} in target/fuzzall/found/{first.name}")


def sort_there(args):
    fuzzall = os.path.expanduser(f"~/{REMOTE_ROOT}/target/fuzzall")
    bin_directory = f"{fuzzall}/bin"
    with open(f"{fuzzall}/loop.want") as f:
        newest = f.read().strip()
    if not os.path.exists(f"{bin_directory}/{newest}/core/target/release/derust"):
        return f"{newest} is not built yet: tools/fuzzloop.sh does that when its round ends"
    os.environ["DERUST_CACHE"] = os.path.expanduser(f"~/{REMOTE_ROOT}/target/std")
    paths = sorted(glob.glob(f"{fuzzall}/found/*{args.only}*"))
    findings = [Finding(p) for p in paths if os.path.exists(f"{p}/log")]
    if not args.all:
        findings = [f for f in findings if f.verdict() is None]
    print(f"{len(findings)} findings, with {newest}", flush=True)

    def work(finding):
        finding.save_verdict(judge(finding, bin_directory, newest), newest)

    with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        list(pool.map(work, findings))
    report(findings)


def call_there(args):
    options = ["--only", shlex.quote(args.only)] + (["--all"] if args.all else [])
    # `python3 -` reads this file from stdin, so nothing has to be copied. `busy` is the queue for heavy work there.
    command = f"cd ~/{REMOTE_ROOT} && export TMPDIR=$PWD/target/tmp && ./busy timeout 3000 python3 - --there {' '.join(options)}"
    with open(__file__) as f:
        return subprocess.run(["ssh", HOST, command], stdin=f).returncode


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--all", action="store_true", help="also those that have a verdict")
    parser.add_argument("--only", default="", help="part of the name of a finding")
    parser.add_argument("--there", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    return sort_there(args) if args.there else call_there(args)


if __name__ == "__main__":
    sys.exit(main())

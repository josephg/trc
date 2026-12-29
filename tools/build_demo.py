#!/usr/bin/env python3
"""What `derust build` gains over cargo, on the machine for benchmarks:

    q bench --build release --data build-demo -- 'tools/build_demo.py $DERUST [NAME..] [--rounds N]'

Four ways to build a project, all with 16 threads, in turns, each in a target folder of its own in memory:
    cargo + rustc         as it comes: dev profile, incremental
    cargo + derust        RUSTC=derust
    derust build          leaves a process behind, which does the next build
    derust, no process    DERUST_KEEP=0: each build begins from what is on the disk
and four things to do: a clean build, nothing, an edit in the program, an edit in a library of the project. For the second way with a process, a clean build
begins without one. An edit changes a number in a body that runs or could run, each time another one, so that no cache has it. Prints the median and the
least of the rounds in seconds, then the memory of the process that stays. After each edit the program must still run and say the same as that of cargo.

The projects, with the crates that they need, are the data `build-demo` of the queue; `bigtree` is tests/bigtree, whose libraries are all of the registry, so that
it has no edit in a library; the programs of ratatui want a terminal and are not run."""
import argparse
import collections
import glob
import os
import re
import shutil
import signal
import statistics
import subprocess
import sys
import time

import rustversion  # noqa: F401  rustc and cargo of the version that we follow

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEMO = os.environ.get("DATA", "/no-data") + "/build-demo"
WORK = f"/dev/shm/derust-demo-{os.getpid()}"
THREADS = "16"
# name: (program, how it is called, edits: {what: (file, text, text with @ for the number)})
PROJECTS = {
    "bigtree": ("bigtree", [], {"an edit in the program": ("src/main.rs", "fn main() {", "fn main() { std::hint::black_box(@);")}),
    "ripgrep": ("rg", ["--help"], {
        "an edit in the program": ("crates/core/main.rs", "fn main() -> ExitCode {", "fn main() -> ExitCode { std::hint::black_box(@);"),
        "an edit in a library": ("crates/globset/src/lib.rs", "    pub fn is_empty(&self) -> bool {", "    pub fn is_empty(&self) -> bool { std::hint::black_box(@);")}),
    "ratatui": (None, [], {"an edit in a library": ("ratatui-core/src/buffer/buffer.rs", "    pub fn reset(&mut self) {", "    pub fn reset(&mut self) { core::hint::black_box(@);")}),
}
WAYS = ["cargo + rustc", "cargo + derust", "derust build", "derust, no process"]


class Way:
    def __init__(self, way, name, compiler):
        self.way, self.name = way, name
        self.sources, self.target = f"{WORK}/{name}/{WAYS.index(way)}/source", f"{WORK}/{name}/{WAYS.index(way)}/target"
        shutil.copytree(f"{ROOT}/tests/bigtree" if name == "bigtree" else f"{DEMO}/{name}", self.sources, symlinks=True, ignore=shutil.ignore_patterns("target", ".git"))
        subprocess.run(["chmod", "-R", "u+w", self.sources], check=True)  # data can't be written
        self.env = {**os.environ, "CARGO_NET_OFFLINE": "true", "CARGO_TERM_COLOR": "never", "CARGO_TARGET_DIR": self.target, "RUSTFLAGS": ""}
        if name != "bigtree":
            self.env["CARGO_HOME"] = f"{WORK}/cargo-home"
        if way == "cargo + derust":
            self.env["RUSTC"] = compiler
        if way == "derust, no process":
            self.env["DERUST_KEEP"] = "0"
        self.command = ["cargo" if way.startswith("cargo") else compiler, "build", "--locked", f"-j{THREADS}"]
        self.program = f"{self.target}/{'' if way.startswith('cargo') else 'derust/'}debug/{PROJECTS[name][0]}"

    def build(self):
        time.sleep(0.3)  # the disk and the last process come to rest, and no file is as new as the build
        started = time.perf_counter()
        done = subprocess.run(self.command, cwd=self.sources, env=self.env, stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace")
        seconds = time.perf_counter() - started
        if done.returncode != 0:
            raise RuntimeError(f"{self.name}, {self.way}: " + "\n".join(done.stderr.splitlines()[-12:]))
        return seconds

    def clean(self):
        self.stop()
        shutil.rmtree(self.target, ignore_errors=True)

    def edit(self, file, old, new, number):
        """In the form with a number the text is found again by its beginning and end."""
        path = f"{self.sources}/{file}"
        with open(path) as f:
            text = f.read()
        before, after = map(re.escape, new.split("@"))
        text, n = re.subn(f"{before}\\d+{after}", lambda _: new.replace("@", str(number)), text)
        if not n:
            assert old in text, (path, old)
            text = text.replace(old, new.replace("@", str(number)), 1)
        with open(path, "w") as f:
            f.write(text)

    def engine(self):
        """The processes that stay: that of the engine last."""
        found = []
        for path in glob.glob("/proc/[0-9]*/cwd"):
            try:
                if os.readlink(path).startswith(f"{self.target}/"):
                    found.append(int(path.split("/")[2]))
            except OSError:
                pass
        return sorted(found)

    def stop(self):
        for pid in self.engine():
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass

    def memory(self):
        sizes = []
        for pid in self.engine():
            with open(f"/proc/{pid}/status") as f:
                sizes.append(int(re.search(r"VmRSS:\s+(\d+)", f.read())[1]) / 1024)
        return sum(sizes)

    def says(self):
        if not PROJECTS[self.name][0]:
            return None
        done = subprocess.run([self.program, *PROJECTS[self.name][1]], cwd=self.sources, stdin=subprocess.DEVNULL, capture_output=True, timeout=60)
        return done.returncode, done.stdout


def demo(name, compiler, rounds):
    times, memory = collections.defaultdict(list), []
    ways = [Way(way, name, compiler) for way in WAYS]
    edits = PROJECTS[name][2]
    number = 1000
    try:
        for r in range(rounds):
            turns = ways[r % 4 :] + ways[: r % 4]
            for w in turns:
                w.clean()
                times["a clean build", w.way].append(w.build())
            for w in turns:
                times["nothing to do", w.way].append(w.build())
            for what, (file, old, new) in edits.items():
                for _ in range(2):
                    number += 1
                    for w in turns:
                        w.edit(file, old, new, number)
                        times[what, w.way].append(w.build())
                    said = {w.way: w.says() for w in ways}
                    if len(set(said.values())) != 1:
                        raise RuntimeError(f"{name}: the programs say different things: { {way: (code, len(out)) for way, (code, out) in said.items()} }")
            memory.append(ways[2].memory())
    finally:
        for w in ways:
            w.stop()
    print(f"\n{name}, {rounds} rounds: median (least) in seconds")
    print(f"{'':24}" + "".join(f"{way:>22}" for way in WAYS))
    for what in ["a clean build", "nothing to do", *edits]:
        cells = [times[what, way] for way in WAYS]
        print(f"{what:24}" + "".join(f"{f'{statistics.median(x):.3f} ({min(x):.3f})':>22}" for x in cells))
    print(f"the process that stays: {statistics.median(memory):.0f} MB after the edits of a round", flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("compiler")
    parser.add_argument("names", nargs="*", default=list(PROJECTS))
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    compiler = os.path.abspath(args.compiler)
    failed = False
    try:
        shutil.copytree(f"{DEMO}/cargo-home", f"{WORK}/cargo-home")
        subprocess.run(["chmod", "-R", "u+w", WORK], check=True)  # cargo unpacks the crates there
        for name in args.names or PROJECTS:
            try:
                demo(name, compiler, args.rounds)
            except RuntimeError as problem:
                failed = True
                print(f"FAILED {problem}", flush=True)
    finally:
        shutil.rmtree(WORK, ignore_errors=True)
    sys.exit(failed)


main()

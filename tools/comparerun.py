#!/usr/bin/env python3
"""tools/comparerun.py JOB LABEL=COMPILER..: one job of tools/compare.py, on the machine for benchmarks and alone there. JOBS below names them.
Each takes about a minute, so that others get their turn in between.

The compilers take turns, each round in another order. All samples are kept; tools/compare.py judges them. What a compiler cannot build is
no number but a line in `missing`: it must never look as if it were fast. The last line is `RESULT` and JSON:
{"samples": {name: {label: [numbers]}}, "missing": {name: why}}. The inputs are in HERE and never change."""
import collections
import glob
import hashlib
import json
import os
import random
import re
import shutil
import subprocess
import sys
import tempfile
import time

import rustversion  # noqa: F401  first: cargo and rustc of the version that we follow
import manyfiles
import oneprocess

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HERE = "/scratch/derust/speed"
CARGO = f"{HERE}/cargo"
WORK = f"/dev/shm/derust-speed/{os.getpid()}"  # in memory: a call of 200 ms took 600 while the disk wrote what the one before had made
PAUSE = 0.03  # s, see "The clock" in docs/EXPERIMENTS.md
KEYS = {}  # {label: hash of the compiler}
BORROWCK = {"": "no", " borrowck": "yes"}  # the second only if all compilers have one, see `without_borrowck`
CORES = {1: "2", 8: "0-7"}  # one thread of each core
IMAGES = 4  # of the library, for the empty program: see tools/creeprun.py
# Crates of tests/bigtree with much code of one kind each, as cargo compiles them.
CRATES = ["tokio", "serde_core", "syn", "regex_automata", "clap_builder", "hyper", "reqwest", "wasmparser", "winnow", "zerocopy", "chrono", "proptest", "nix", "serde_json"]
# What programs do when they run, on the sources of all of them.
COMMANDS = {
    "ripgrep-16.0.0": ("rg", ["--sort", "path", "-c", r"fn \w+\(.*self", "SOURCES"]),
    "fd-find-10.5.2": ("fd", ["-j1", "-e", "rs", ".", "SOURCES"]),
    "tokei-15.0.0": ("tokei", ["SOURCES"]),
    "grex-1.4.6": ("grex", ["-d", "-w", "-r", *(f"ab{i * 7919 % 1000}x{i}" for i in range(150))]),
}
# fd-find without jemalloc: that is C, and to configure and make it takes most of the time.
FEATURES = {"fd-find-10.5.2": ["--no-default-features", "--features", "completions"]}
# (what, crate, file, old, new, does it compile?). The first are bodies, the last change items.
EDITS = [
    ("body in the program", "bigtree", "src/main.rs", "fn main() {", 'fn main() { println!("{}", 6 * 7);', True),
    ("lines move in the program", "bigtree", "src/main.rs", "mod serve;", "\nmod serve;", True),
    ("body in a library", "bytes", "src/bytes_mut.rs", "1 << (repr + (MIN_ORIGINAL_CAPACITY_WIDTH - 1))", "(1 << (repr + (MIN_ORIGINAL_CAPACITY_WIDTH - 1))) + 0", True),
    ("lines move in a library", "bytes", "src/bytes.rs", "impl Bytes {", "\n\n\nimpl Bytes {", True),
    ("generic body in a library", "itoa", "src/lib.rs", "pub fn new() -> Buffer {", "pub fn new() -> Buffer {\n        let _more = 1 + 1;", True),
    ("type error in a library", "http", "src/status.rs", "as_u16(&self) -> u16 {\n", 'as_u16(&self) -> u16 {\n        let _x: u8 = "no";\n', False),
    ("new fn in a library", "http", "src/status.rs", "impl StatusCode {\n", "impl StatusCode {\n    pub fn new_one(&self) -> u32 { 7 }\n", True),
    ("new field in a library", "http", "src/uri/mod.rs", "    scheme: Scheme,\n", "    pub(crate) unused_: u8,\n    scheme: Scheme,\n", False),  # who makes one lacks it
]
GREX_EDITS = [
    ("body in the program", "grex", "src/main.rs", "fn main() {", 'fn main() { println!("{}", 6 * 7);', True),
    ("lines move in the program", "grex", "src/main.rs", "fn main() {", "\nfn main() {", True),
    ("body in a library", "strsim", "src/lib.rs", "pub fn levenshtein(a: &str, b: &str) -> usize {", "pub fn levenshtein(a: &str, b: &str) -> usize {\n    let _more = 1 + 1;", True),
    ("new fn in a library", "strsim", "src/lib.rs", "pub fn levenshtein(a: &str, b: &str) -> usize {", "pub fn new_one() -> u32 { 7 }\npub fn levenshtein(a: &str, b: &str) -> usize {", True),
]
FILES = {"small": [("empty", 3), ("r100f", 12), ("n100l", 12)], "r1m": [("r1m", 4)], "n1ml": [("n1ml", 3)]}
RUNTIME = [["find", "format", "grid", "hash", "iter", "list", "matmul", "modular"], ["nbody", "parse", "particles", "print", "recurse", "sha", "sieve", "sort"], ["trace", "vec_map", "vec_matrix", "vec_sort", "vec_tree", "vm"]]
AGAIN = 75  # exit code of a process that stays when its tables are full


class Failed(Exception):
    pass


class Samples:
    def __init__(self):
        self.found = collections.defaultdict(lambda: collections.defaultdict(list))
        self.missing = {}

    def add(self, name, label, number):
        self.found[name][label].append(number)

    def add_run(self, name, label, run, units=("ms", "cpu ms", "M", "MB")):
        for unit in units:
            self.add(f"{name} {unit}", label, run[unit])


def measured(command, cwd=None, env=None, good=(0,)):
    """Runs it: wall and processor time, millions of instructions with those of its children, peak memory of the largest process, and what it said."""
    time.sleep(PAUSE)
    with tempfile.TemporaryDirectory(dir=WORK) as folder, open(f"{folder}/said", "w+", errors="replace") as said, open(f"{folder}/out", "w+", errors="replace") as out:
        started = time.perf_counter()
        process = subprocess.Popen(["perf", "stat", "-x,", "-o", f"{folder}/count", "-e", "instructions:u", *command], cwd=cwd, env=env, stdin=subprocess.DEVNULL, stdout=out, stderr=said)
        _, status, used = os.wait4(process.pid, 0)
        ms = 1000 * (time.perf_counter() - started)
        process.returncode = os.waitstatus_to_exitcode(status)
        said.seek(0)
        text = said.read()
        if process.returncode not in good:
            raise Failed(f"exit {process.returncode}: {oneprocess.cause(text)[:300]}")
        with open(f"{folder}/count") as f:
            count = int(re.search(r"^(\d+),\w*,instructions", f.read(), re.M)[1]) / 1e6
        return {"ms": ms, "cpu ms": 1000 * (used.ru_utime + used.ru_stime), "M": count, "MB": used.ru_maxrss / 1024, "said": text, "size": os.path.getsize(f"{folder}/out")}


def in_turns(labels, rounds):
    for _ in range(rounds):
        yield from random.sample(labels, len(labels))


def cache_of(label):
    """The folder with the images of the library of that compiler, kept from job to job: one for each, so that none uses those of another."""
    return f"{HERE}/std/{KEYS[label]}"


def our(label, **more):
    return dict(os.environ, DERUST_CACHE=cache_of(label), CARGO_HOME=CARGO, CARGO_NET_OFFLINE="true", CARGO_TERM_COLOR="never", CARGO_INCREMENTAL="0", RUSTUP_AUTO_INSTALL="0", **more)


# ---- single calls of the compiler ----


def one_call(samples, name, label, command, jobs, cwd=None, env=None, phases=False):
    run = measured(["taskset", "-c", CORES[jobs], *command, "-j", str(jobs)], cwd, env)
    samples.add_run(f"{name} -j{jobs}", label, run, ("ms", "M", "MB") if jobs == 1 else ("ms", "MB"))
    if phases:
        for phase, ms in re.findall(r"(\w+) ([\d.]+)", run["said"].split("| ")[0]):
            samples.add(f"{name} -j{jobs}: {phase} ms", label, float(ms))


def files(samples, compilers, chosen):
    """Generated crates of many files, and an empty program with several images of the library."""
    empty = f"{WORK}/empty.rs"
    for name, rounds in chosen:
        path = empty if name == "empty" else manyfiles.tree(name)
        for more, borrowck in BORROWCK.items():
            for label in in_turns(list(compilers), rounds):
                for image in range(IMAGES) if name == "empty" else [None]:
                    env = our(label) if image is None else dict(our(label), DERUST_CACHE=f"{cache_of(label)}-{image}")
                    command = [compilers[label], "--edition", "2021", path, "-o", f"{WORK}/out", "--time", "-C", f"borrowck={borrowck}"]
                    for jobs in CORES:
                        attempt(samples, f"{name}{more} -j{jobs}", label, lambda: one_call(samples, f"{name}{more}", label, command, jobs, env=env, phases=name != "empty"))


def attempt(samples, name, label, what):
    """What fails once is not tried again."""
    if f"{name} [{label}]" in samples.missing:
        return
    try:
        what()
    except Failed as why:
        samples.missing[f"{name} [{label}]"] = str(why)


def elsewhere(words):
    """The same call, but others still need what is in its folder."""
    out = f"{WORK}/crate"
    os.makedirs(out, exist_ok=True)
    return [out if before == "--out-dir" else word for before, word in zip(["", *words], words)]


def calls_of_crates(label, compiler, chosen=CRATES, **more):
    """{crate: (words of cargo's call, folder, environment)} with all built that they need."""
    notes, env, _ = noted_calls("bigtree", compiler, label, **more)
    found = {}
    for call in oneprocess.read_calls(notes, env):
        if not call.runs and call.library and call.name in chosen:
            found.setdefault(call.name, []).append(call)
    # Of two versions the newer, and if that is compiled twice the one with more features: the same for every compiler.
    rank = lambda call: ([int(x) for x in re.findall(r"\d+", call.environment["CARGO_PKG_VERSION"])], [x for x in call.words if x.startswith("feature=")])
    newest = {name: max(calls, key=lambda call: (rank(call)[0], len(rank(call)[1]), rank(call)[1])) for name, calls in found.items()}
    return {name: ([compiler, *elsewhere(call.words)], call.directory, dict(env, **call.environment)) for name, call in newest.items()}


def crates(samples, compilers, chosen):
    calls = {}
    for label, compiler in compilers.items():
        try:
            calls[label] = calls_of_crates(label, compiler)
        except Failed as why:
            samples.missing[f"crates [{label}]"] = str(why)
    for name in chosen:
        for more, borrowck in BORROWCK.items():
            for label in in_turns(list(calls), 4):
                if name not in calls[label]:
                    samples.missing[f"{name} [{label}]"] = "cargo has not called the compiler for it"
                    continue
                words, folder, env = calls[label][name]
                for jobs in CORES:
                    attempt(samples, f"{name}{more} -j{jobs}", label, lambda: one_call(samples, f"{name}{more}", label, [*words, "-C", f"borrowck={borrowck}"], jobs, folder, env))


# ---- whole programs ----


def folder_of(program):
    return f"{HERE}/src/{program}"


def programs(samples, compilers, program):
    """`cargo build` from nothing: without -O, the same with the borrow checker, and with -O. Then the program runs."""
    rounds = {"bigtree": 3, "miniserve-0.35.0": 3}.get(program, 5)
    for variant, options, borrowck in [*((more, [], how) for more, how in BORROWCK.items()), (" -O", ["--release"], "no")]:
        name, places = f"{program}{variant}", {label: f"{WORK}/whole-{label}" for label in compilers}

        def build():
            shutil.rmtree(places[label], ignore_errors=True)
            env = our(label, RUSTC=compilers[label], DERUST_BORROWCK=borrowck)
            samples.add_run(f"cargo {name}", label, measured(["cargo", "build", "--offline", "--locked", *FEATURES.get(program, []), *options, "--target-dir", places[label]], folder_of(program), env))

        for label in in_turns(list(compilers), rounds):
            attempt(samples, f"cargo {name}", label, build)
        if program in COMMANDS and not borrowck == "yes":
            binary, arguments = COMMANDS[program]
            arguments = [x.replace("SOURCES", f"{HERE}/src") for x in arguments]
            for label in in_turns(list(compilers), 10):
                path = f"{places[label]}/{'release' if options else 'debug'}/{binary}"
                if os.path.exists(path):
                    attempt(samples, f"runs {name}", label, lambda: samples.add_run(f"runs {name}", label, measured([path, *arguments]), ("ms", "M")))
                    samples.add(f"runs {name} program MB", label, os.path.getsize(path) / 1e6)
        for place in places.values():
            shutil.rmtree(place, ignore_errors=True)


# ---- all in one process ----


def noted_calls(program, compiler, label, **more):
    """Builds it with cargo, and notes each call. What tools/oneprocess.py needs to make a plan. `more`: for the environment."""
    old, notes = f"{WORK}/noted-{label}", f"{WORK}/notes-{label}"
    for folder in (old, notes):
        shutil.rmtree(folder, ignore_errors=True)
    os.makedirs(notes)
    wrapper = f"{WORK}/wrapper-{label}"
    with open(wrapper, "w") as f:
        f.write(f'#!/bin/bash\ncase " $* " in *" -vV "*) exec "$DERUST" "$@";; esac\n"$DERUST" "$@"\ncode=$?\n{oneprocess.NOTES}exit $code\n')
    os.chmod(wrapper, 0o755)
    env = our(label, RUSTC=wrapper, DERUST=compiler, DERUST_CALLS=notes, **more)
    done = subprocess.run(["cargo", "build", "--offline", "--locked", "--target-dir", old], cwd=folder_of(program), env=env, capture_output=True, text=True, errors="replace")
    if done.returncode != 0:
        raise Failed(f"{program} does not build: {oneprocess.cause(done.stderr)}")
    return notes, env, old


def plan_for(noted, target, options):
    """A file with the plan for a build into the folder `target`, which is emptied."""
    notes, env, old = noted
    shutil.rmtree(target, ignore_errors=True)
    os.makedirs(target)
    _, dropped = oneprocess.make_plan(notes, env, old, target, f"{target}/plan", options)
    return f"{target}/plan", dropped


def engine(samples, compilers, program):
    """Clean builds of all crates, macros and build scripts by one process, without cargo."""
    first = next(iter(compilers))
    noted = noted_calls(program, compilers[first], first)
    for label, compiler in compilers.items():
        os.environ["DERUST_CACHE"] = cache_of(label)
        oneprocess.make_images(compiler, f"{WORK}/images-{label}")
    for more, borrowck in BORROWCK.items():
        for threads in (8, 16):
            name = f"engine {program}{more} -j{threads}"

            def build():
                plan, dropped = plan_for(noted, f"{WORK}/engine-{label}", ["-C", f"borrowck={borrowck}"])
                if dropped:
                    samples.missing[f"{name}, a part"] = "; ".join(dropped)
                samples.add_run(name, label, measured([compilers[label], "x.rs", f"-j{threads}"], env=our(label, DERUST_WORLD=plan, RUSTC=compilers[label])))

            for label in in_turns(list(compilers), 5):
                attempt(samples, name, label, build)


class Staying:
    """A process of the engine that stays after its build."""

    def __init__(self, compiler, label, plan):
        self.log = open(f"{WORK}/staying-{label}.err", "w")
        self.process = subprocess.Popen([compiler, "x.rs", "-j8"], env=our(label, DERUST_WORLD=plan, DERUST_STAY="1", RUSTC=compiler), stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.log, text=True)
        self.code, _ = self.answer()

    def answer(self):
        for line in self.process.stdout:
            if line.startswith("built "):
                _, code, ms = line.split()
                return int(code), float(ms)
        raise Failed(f"the process that stays has ended with {self.process.wait()}")

    def build(self):
        started = time.perf_counter()
        self.process.stdin.write("build\n")
        self.process.stdin.flush()
        code, _ = self.answer()
        return code, 1000 * (time.perf_counter() - started)

    def memory(self):
        with open(f"/proc/{self.process.pid}/status") as f:
            return int(re.search(r"VmRSS:\s+(\d+)", f.read())[1]) / 1024

    def end(self):
        self.process.stdin.close()
        self.process.wait(timeout=30)
        self.log.close()


def own_sources(noted):
    """Copies the sources of all packages of a build, as the registry must not be edited, and has the notes name the copies. {package: folder}."""
    notes, _, _ = noted
    place = f"{WORK}/sources"
    shutil.rmtree(place, ignore_errors=True)
    places, texts = {}, {}
    for name in os.listdir(notes):
        with open(f"{notes}/{name}", errors="surrogateescape") as f:
            texts[name] = f.read()
        folder = re.search(r"\0CARGO_MANIFEST_DIR=([^\0]*)", texts[name])[1]
        places[folder] = f"{place}/{os.path.basename(folder)}"
    for old, new in places.items():
        shutil.copytree(old, new, symlinks=True, ignore=shutil.ignore_patterns("target", ".git"))
    longest = sorted(places, key=len, reverse=True)
    pattern = re.compile("|".join(map(re.escape, longest)) + r"(?![-\w.])")
    for name, text in texts.items():
        with open(f"{notes}/{name}", "w", errors="surrogateescape") as f:
            f.write(pattern.sub(lambda x: places[x[0]], text))
    return {re.sub(r"-\d[^/]*$", "", os.path.basename(new)): new for new in places.values()}


def edits(samples, compilers, program, changes):
    """Edits of a program with a process that stays, and with cargo."""
    first = next(iter(compilers))
    noted = noted_calls(program, compilers[first], first)
    folders = own_sources(noted)
    for label, compiler in compilers.items():
        os.environ["DERUST_CACHE"] = cache_of(label)
        oneprocess.make_images(compiler, f"{WORK}/images-{label}")
    for more, borrowck in BORROWCK.items():
        stay = {}

        def begin(label):
            plan, _ = plan_for(noted, f"{WORK}/stay-{label}", ["-C", f"borrowck={borrowck}"])
            stay[label] = Staying(compilers[label], label, plan)
            if stay[label].code != 0:
                stay.pop(label).end()
                raise Failed("the first build of the process that stays fails")

        for label in compilers:
            attempt(samples, f"edits {program}{more}", label, lambda: begin(label))
            if label in stay:
                samples.add(f"edit {program}{more}: before all MB", label, stay[label].memory())
        for what, *edit, compiles in [("nothing", None, None, None, None, True), *changes]:
            for _ in range(4):
                for back in (False, True):
                    if edit[0]:
                        change(folders[edit[0]], *edit[1:], back)
                    for label in random.sample(list(stay), len(stay)):
                        one_edit(samples, stay, label, begin, f"edit {program}{more}: {what}", back, compiles)
        for staying in stay.values():
            staying.end()
    edits_with_cargo(samples, compilers, program, changes[0])


def change(folder, file, old, new, back):
    path = f"{folder}/{file}"
    if not os.path.exists(path):
        raise Failed(f"{path} is not there")
    with open(path) as f:
        text = f.read()
    if back:
        old, new = new, old
    if old not in text:
        raise Failed(f"{path} has no `{old[:60]}`")
    with open(path, "w") as f:
        f.write(text.replace(old, new, 1))


def one_edit(samples, stay, label, begin, name, back, compiles):
    before = stay[label].memory()
    code, ms = stay[label].build()
    if code == AGAIN:
        samples.add(f"{name}: tables full", label, 1)
        stay[label].end()
        begin(label)
        return
    if (code == 0) != (compiles or back):
        samples.missing[f"{name} [{label}]"] = f"exit {code}"
        return
    samples.add(f"{name}{'' if compiles or not back else ', mended'} ms", label, ms)
    samples.add(f"{name} grows MB", label, stay[label].memory() - before)


def edits_with_cargo(samples, compilers, program, edit):
    folder = f"{WORK}/cargo-edit"
    shutil.rmtree(folder, ignore_errors=True)
    shutil.copytree(folder_of(program), folder)
    build = lambda label: measured(["cargo", "build", "--offline", "--locked", "--target-dir", f"{WORK}/edited-{label}"], folder, our(label, RUSTC=compilers[label]))
    for label in compilers:
        attempt(samples, f"cargo edit {program}", label, lambda: build(label))
    good = [x for x in compilers if f"cargo edit {program} [{x}]" not in samples.missing]
    what, _, file, old, new, _ = edit
    for _ in range(4):
        for back in (False, True):
            change(folder, file, old, new, back)
            for label in random.sample(good, len(good)):
                samples.add_run(f"cargo edit {program}: {what}", label, build(label), ("ms",))
                samples.add_run(f"cargo edit {program}: nothing", label, build(label), ("ms",))


# ---- rustc beside derust ----

# Each as its user has it. rustc links with lld by itself. `rustc fast`: its parallel front end, which stable has but does not offer, and mold.
# derust writes only lines for debuggers, where rustc also writes types and variables: `rustc fast, lines` does as much as derust.
MOLD = f"{HERE}/mold/libexec/mold"
FAST = f"-Zthreads=8 -Clinker-features=-lld -Clink-arg=-B{MOLD}"
# derust has no borrow checker for now; rustc always runs its own. `borrowck_share` says how much of rustc's time that is.
MAIN = {"ripgrep-16.0.0": ("crates/core/main.rs", "fn main() -> ExitCode {")}  # of the others: src/main.rs
RUSTC_CRATES = ["tokio", "syn", "regex_automata", "serde_core", "clap_builder", "zerocopy"]


UNCHECKED = "derust, no loans"


def beside(compilers):
    """{side: (compiler, environment)}. Cargo has its own defaults here, incremental builds too."""
    derust = compilers["derust"]
    KEYS.update({side: KEYS["derust"] for side in (UNCHECKED, "rustc", "rustc fast", "rustc fast, lines")})
    fast = f"{WORK}/rustc-fast"
    with open(fast, "w") as f:
        # Not for what build scripts try out: they would find a nightly rustc, and crates would choose other code.
        f.write(f'#!/bin/bash\n[ -z "$NUM_JOBS" ] || exec rustc "$@"\ncase " $* " in *" -vV "*|*" --print"*) exec rustc "$@";; esac\nRUSTC_BOOTSTRAP=1 exec rustc {FAST} "$@"\n')
    os.chmod(fast, 0o755)
    # Moves are always checked; what the switch leaves out is loans and lifetimes.
    sides = {"derust": (derust, {"DERUST_BORROWCK": "yes"}), UNCHECKED: (derust, {"DERUST_BORROWCK": "no"})}
    sides.update({"rustc": ("rustc", {}), "rustc fast": (fast, {}), "rustc fast, lines": (fast, {"CARGO_PROFILE_DEV_DEBUG": "line-tables-only"})})
    if not os.path.exists(f"{MOLD}/ld"):
        raise Failed(f"{MOLD}/ld is not there: tools/compare.py --rustc puts it there")
    program = f"{WORK}/linked"
    subprocess.run([fast, f"{WORK}/empty.rs", "-o", program], check=True)
    if b"mold" not in subprocess.run(["readelf", "-p", ".comment", program], capture_output=True).stdout:
        raise Failed("`rustc fast` does not link with mold")
    return sides


def as_project(name):
    """A generated crate of many files as a project of cargo."""
    folder = f"{WORK}/{name}"
    shutil.copytree(os.path.dirname(manyfiles.tree(name)), f"{folder}/src")
    with open(f"{folder}/Cargo.toml", "w") as f:
        # What it warns of is not what this measures.
        f.write(f'[package]\nname = "{name}"\nversion = "0.0.0"\nedition = "2021"\n[lints.rust]\nwarnings = "allow"\n[workspace]\n')
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=folder, env=our("derust"), check=True, stderr=subprocess.DEVNULL)
    return folder


def rustc_programs(samples, compilers, name, command, rounds, only=None):
    """`cargo build` or `cargo check` from nothing, and again after an edit of a body in the program."""
    sides = {side: x for side, x in beside(compilers).items() if not only or side in only}
    if name in PROGRAMS:
        folder = f"{WORK}/{name}"
        shutil.copytree(folder_of(name), folder)
    else:
        folder = as_project(name)
    if command == "check":
        sides.pop("rustc fast, lines", None)  # there is nothing to link or to write for debuggers

    def cargo(side, what):
        compiler, more = sides[side]
        env = our(side, RUSTC=compiler, **more)
        del env["CARGO_INCREMENTAL"]
        run = measured(["cargo", command, "--offline", "--locked", *FEATURES.get(name, []), "--target-dir", f"{WORK}/target-{side.replace(' ', '-')}"], folder, env)
        samples.add_run(f"{command} {name}: {what}", side, run, ("ms", "cpu ms", "MB"))

    for side in in_turns(list(sides), rounds):
        shutil.rmtree(f"{WORK}/target-{side.replace(' ', '-')}", ignore_errors=True)
        attempt(samples, f"{command} {name}", side, lambda: cargo(side, "from nothing"))
    file, old = MAIN.get(name, ("src/main.rs", "fn main() {"))
    new = f'{old} println!("{{}}", 6 * 7);'
    for _ in range(rounds):
        for back in (False, True):
            change(folder, file, old, new, back)
            for side in random.sample(list(sides), len(sides)):
                attempt(samples, f"{command} {name}", side, lambda: cargo(side, "after an edit"))


def rustc_crates(samples, compilers, chosen):
    """One call of the compiler for a crate of others, as cargo makes it, and the same as `cargo check` does."""
    sides, calls = beside(compilers), {}
    sides.pop("rustc fast, lines")  # crates of others are only compiled once: the default is what one waits for
    for side, (compiler, more) in sides.items():
        calls[side] = calls_of_crates(side, compiler, chosen, **more)
    for name in chosen:
        for side in in_turns(list(sides), 4):
            words, folder, env = calls[side][name]
            for what in ("build", "check"):
                command = [x.replace(",link", "") if what == "check" and "dep-info" in x else x for x in words]
                attempt(samples, f"{what} crate {name}", side, lambda: samples.add_run(f"{what} crate {name}", side, measured(command, folder, dict(env, **sides[side][1])), ("ms", "cpu ms", "MB")))


SUMMARIZE = f"{HERE}/measureme/bin/summarize"  # reads what `rustc -Zself-profile` writes
# The borrow checker, and the questions about types that only it asks.
OF_BORROWCK = re.compile(r"mir_borrowck|type_op_\w+|implied_outlives_bounds\w*")


def borrowck_share(samples, compilers, name):
    """How much of its processor time rustc spends in its borrow checker, in % of all crates of a program together. Not what it needs MIR for besides."""
    if not os.path.exists(SUMMARIZE):
        raise Failed(f"{SUMMARIZE} is not there: tools/compare.py --rustc puts it there")
    profiles, wrapper = f"{WORK}/profiles", f"{WORK}/rustc-profiled"
    with open(wrapper, "w") as f:
        f.write(f'#!/bin/bash\n[ -z "$NUM_JOBS" ] || exec rustc "$@"\ncase " $* " in *" -vV "*|*" --print"*) exec rustc "$@";; esac\nRUSTC_BOOTSTRAP=1 exec rustc -Zself-profile={profiles} "$@"\n')
    os.chmod(wrapper, 0o755)
    for command in ("build", "check"):
        shutil.rmtree(profiles, ignore_errors=True)
        os.makedirs(profiles)
        measured(["cargo", command, "--offline", "--locked", *FEATURES.get(name, []), "--target-dir", f"{WORK}/profiled-{command}"], folder_of(name), our("derust", RUSTC=wrapper))
        own = every = 0
        for file in glob.glob(f"{profiles}/*.mm_profdata"):
            subprocess.run([SUMMARIZE, "summarize", "--json", file.removesuffix(".mm_profdata")], cwd=profiles, check=True, stdout=subprocess.DEVNULL)
            with open(file.removesuffix(".mm_profdata") + ".json") as f:
                for query in json.load(f)["query_data"]:
                    ns = query["self_time"]["secs"] * 1e9 + query["self_time"]["nanos"]
                    every += ns
                    own += ns if OF_BORROWCK.fullmatch(query["label"]) else 0
        if not own:
            raise Failed("no borrow checker in rustc's profile: its queries have other names now")
        samples.add(f"rustc's borrow checker, {command} {name} %", "rustc", 100 * own / every)


# ---- how fast programs run ----


def runtime(samples, compilers, option, chosen):
    """bench/runtime. The layouts of a program are its samples."""
    out = f"{WORK}/runtime.json"
    names = [f"{compiler}{',-O' if option else ''}={label}" for label, compiler in compilers.items()]
    if len(names) == 1:
        names.append(names[0].rpartition("=")[0] + "=same")
    # Cores 0-7 each alone: one program at a time, on core 2.
    subprocess.run([sys.executable, f"{ROOT}/bench/runtime/run.py", "-c", "2", "-k", "4", "-n", "4", "-s", "1", "-p", ",".join(chosen), "-o", out, *names], check=True, stdout=subprocess.DEVNULL)
    with open(out) as f:
        for program, by_label in json.load(f)["runs"].items():
            for label in compilers:
                for measure, unit in [("ms", "ms"), ("ins", "M")]:
                    for layout in by_label[label][measure]:
                        samples.add(f"bench {program}{option} {unit}", label, sorted(layout)[len(layout) // 2])


def warm(compilers):
    """The library's images are made before anything is timed: for programs and for macros, with -O and without, and several for the empty program."""
    empty = f"{WORK}/empty.rs"
    with open(empty, "w") as f:
        f.write("fn main() {}\n")
    with open(f"{WORK}/macros.rs", "w") as f:
        f.write("")
    for label, compiler in compilers.items():
        with open(compiler, "rb") as f:
            KEYS[label] = f"{hashlib.file_digest(f, 'sha256').hexdigest()[:12]}-{label}"
        kinds = [[*option, *kind] for option in ([], ["-O"]) for kind in ([empty], ["--crate-type", "proc-macro", "--crate-name", "macros", f"{WORK}/macros.rs"])]
        for cache, calls in [(cache_of(label), kinds), *((f"{cache_of(label)}-{i}", [[empty]]) for i in range(IMAGES))]:
            if os.path.exists(f"{cache}/made"):
                continue
            os.makedirs(cache, exist_ok=True)
            for words in calls:
                subprocess.run([compiler, *words, "-o", f"{WORK}/out"], env=dict(our(label), DERUST_CACHE=cache), stderr=subprocess.DEVNULL, check=True)
            with open(f"{cache}/made", "w"):
                pass


def without_borrowck(compilers):
    """Those that have no borrow checker: they refuse to be asked for one. Whatever else goes wrong is not taken for that."""
    without = []
    for label, compiler in compilers.items():
        done = subprocess.run([compiler, f"{WORK}/empty.rs", "-o", f"{WORK}/out", "-C", "borrowck=yes"], env=our(label), capture_output=True, text=True, errors="replace")
        if done.returncode != 0 and not ("borrowck" in done.stderr and "panicked" not in done.stderr):
            raise Failed(f"{label} fails with the borrow checker: {oneprocess.cause(done.stderr)[:300]}")
        if done.returncode != 0:
            without.append(label)
    return without


PROGRAMS = ["ripgrep-16.0.0", "fd-find-10.5.2", "grex-1.4.6", "just-1.60.0", "tokei-15.0.0", "miniserve-0.35.0", "bigtree"]
JOBS = {
    **{f"files:{size}": lambda *x, chosen=chosen: files(*x, chosen) for size, chosen in FILES.items()},
    "crates:1": lambda *x: crates(*x, CRATES[::2]),
    "crates:2": lambda *x: crates(*x, CRATES[1::2]),
    **{f"programs:{name}": lambda *x, name=name: programs(*x, name) for name in PROGRAMS},
    **{f"engine:{name}": lambda *x, name=name: engine(*x, name) for name in ("ripgrep-16.0.0", "grex-1.4.6", "miniserve-0.35.0", "bigtree")},
    "edits:grex": lambda *x: edits(*x, "grex-1.4.6", GREX_EDITS),
    "edits:bigtree": lambda *x: edits(*x, "bigtree", EDITS),
    **{f"rustc:{command} {name}": lambda *x, name=name, command=command, rounds=rounds: rustc_programs(*x, name, command, rounds)
       for name, rounds in (("ripgrep-16.0.0", 3), ("grex-1.4.6", 3), ("just-1.60.0", 2), ("bigtree", 2), ("r100f", 3), ("n100l", 3)) for command in ("build", "check")},
    **{f"rustc:share {name}": lambda *x, name=name: borrowck_share(*x, name) for name in ("ripgrep-16.0.0", "grex-1.4.6", "just-1.60.0", "bigtree")},
    "rustc:crates 1": lambda *x: rustc_crates(*x, RUSTC_CRATES[::2]),
    "rustc:crates 2": lambda *x: rustc_crates(*x, RUSTC_CRATES[1::2]),
    **{f"run{option}:{i + 1}": lambda *x, option=option, names=names: runtime(*x, option.replace("-O", " -O"), names) for option in ("", "-O") for i, names in enumerate(RUNTIME)},
}


def main():
    if sys.argv[1:] == ["--jobs"]:
        return print("\n".join(JOBS))
    job, compilers = sys.argv[1].replace("+", " "), dict(x.split("=", 1) for x in sys.argv[2:])
    for old in glob.glob(f"{os.path.dirname(WORK)}/*"):  # of a job that was killed
        if not os.path.exists(f"/proc/{os.path.basename(old)}"):
            shutil.rmtree(old)
    os.makedirs(WORK)
    # tools/manyfiles.py makes its programs below the current folder, once.
    shutil.copytree(f"{ROOT}/bench/inputs", f"{HERE}/bench/inputs", dirs_exist_ok=True)
    os.chdir(HERE)
    samples = Samples()
    try:
        warm(compilers)
        without = without_borrowck(compilers)
        if without:
            # There is nothing to compare with. One line says so, not one for each number.
            del BORROWCK[" borrowck"]
            samples.missing["with the borrow checker"] = f"{', '.join(without)} has none"
        JOBS[job](samples, compilers)
    except (Failed, oneprocess.NotTried) as why:
        samples.missing[job] = str(why)
    finally:
        shutil.rmtree(WORK)
    rounded = {name: {label: [round(x, 3) for x in l] for label, l in by_label.items()} for name, by_label in samples.found.items()}
    print("RESULT " + json.dumps({"samples": rounded, "missing": samples.missing}))


if __name__ == "__main__":
    main()

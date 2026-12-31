#!/usr/bin/env python3
"""All tests. tools/check.sh calls this.

    tools/check.py                       builds the compiler, then runs all steps
    tools/check.py --landing             only the steps that a branch must pass to land
    tools/check.py --pgo                 with the profile-guided build of tools/pgo.sh
    tools/check.py --only wasm           only the steps with this in their name, or one of several: a,b
    tools/check.py --all-output          prints all that the steps say, for tools/known_faults.py
    tools/check.py --hashes FILE         writes the hashes of all outputs there, to compare them with another machine's
    tools/check.py --counts              prints how many tests there are, as COUNTS below has them
    tools/check.py --list                prints the steps and their commands

With $DERUST or $ASSERTS, a compiler that is there already and one with assertions, these are not built (`q test --build iter --build ASSERTS=asserts`).
With $OLD, another compiler, tools/samebytes.py is a step too, whole or in the landing a sample: the output must be the same (`--build OLD=main:iter`).

Several steps run at the same time, those that take longest first, each with a share of $CORES or $JOBS programs at once
(default 4, for a laptop). No program gets more than 20 s of CPU time.
The output of a step comes as a whole when it is done, and at the end the seconds of each.
Expected results are kept in target/oracle of the main checkout. Nothing runs for FreeBSD here, only its hashes are
compared: `REMOTE=HOST tools/freebsd.sh COMPILER` runs the tests on a FreeBSD machine.
"""
import argparse
import concurrent.futures
import glob
import lzma
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time

import known_faults
import together
import rustversion  # rustc of the version that we follow

LINUX = "x86_64-unknown-linux-gnu"
MAC = "aarch64-apple-darwin"
WASM = "wasm32-wasip1"
FREEBSD = "x86_64-unknown-freebsd"
# The crates that plant mistakes in others, and those that show what checked numbers find, are built apart: cargo would give all that to the compiler, too.
WITH_MISTAKES = ["derust-facts", "derust-traits", "derust-traits-world", "derust-traits-edits", "derust-facts-trial"]
UNIT = (f"cargo test --workspace {' '.join('--exclude ' + name for name in WITH_MISTAKES)}"
        f" && cargo test {' '.join('-p ' + name for name in WITH_MISTAKES)}")
HOST = MAC if sys.platform == "darwin" else LINUX

# A list of tests that is shorter is a failure: then files are missing, or a pattern does not find them. Nobody has to raise these numbers when there are more tests; who
# takes some away lowers them, as `--counts` prints them.
COUNTS = {'rejects': 4673, 'tests': 1880, 'wasm': 1861}

ASSERTS = "-O -C debug-assertions=on"
PLAIN = "-O -C debug-assertions=off"
# For the comparison of programs with the library's code from its image and without.
IMAGE_OPTIONS = [
    f"--target {HOST}",
    f"--target {HOST} -O",
    f"--target {WASM} -O",
    f"--target {MAC} -O",
    f"--target {HOST} -O -C panic=abort",
    f"--target {HOST} --test",
    f"--target {HOST} --no-panic-messages",
    f"--target {HOST} -C overflow-checks=off",
    f"--target {WASM}",
    f"--target {MAC} -C panic=abort",
]
# These take longest, so they begin first: at the end nobody waits for one of them.
LONG = ["selfhost", "unwind-O", "unwind-asserts", "precompiled-panic-abort", "realtests", "asserts", "split", "std-images", "hashes"]
CPU_SECONDS = 20
# What finds most in a few minutes: programs that must run, plain and with -O, wrong ones that must be rejected, programs of several crates, real crates, whole projects in one
# process, and all that is marked `quick` in tests/scripts.txt. The unit tests are run before, by the build.
LANDING = """run run-O run-asserts run-wasm-O realtests realtests-O split rejects asserts-rejects realcrates realcrates-O latefuzz-g latefuzz-g-O tempfuzz
tempfuzz-O trees procmac all-errors messages messages-O messages-wasm crates crates-wasm crates_err many-crates projects projects-asserts both-ways
both-ways-wasm itself same-output core-traits trait-edits facts facts-of-crates growth-of-drops declared""".split()


# ---- the tests ----

def files(*patterns):
    found = []
    for pattern in patterns:
        found += sorted(glob.glob(pattern))
    return found


def is_there(path):
    return os.path.isdir(path) or os.path.isfile(path) and os.path.getsize(path) > 0


def without_places(files):
    """Those of FILES that do not say that they print where a fn was called from: with --no-panic-messages there are no places."""
    lines = lambda f: open(os.path.join(f, "main.rs") if os.path.isdir(f) else f, errors="replace").read().splitlines()
    return [f for f in files if "// prints places" not in lines(f)]


def unpack_inputs(names):
    """The generated programs of bench/inputs, in target/bench: those that are not there yet. Without bench/inputs nothing."""
    os.makedirs("target/bench", exist_ok=True)
    for name in names:
        packed, to = f"bench/inputs/{name}.rs.xz", f"target/bench/{name}.rs"
        if os.path.exists(packed) and not is_there(to):
            with lzma.open(packed) as source, open(f"{to}.{os.getpid()}", "wb") as f:
                # The frozen `r*` cannot be compiled where `usize` has 32 bits, by rustc neither. All machines have them so.
                f.write(source.read().replace(b"1 << 40", b"1 << 30"))
            os.replace(f"{to}.{os.getpid()}", to)


class Tests:
    """The lists of tests, by what is done with them."""

    def __init__(self):
        chapters = [f"tests/spec_{x}/*.rs" for x in ("closures", "drop", "macros", "traits")]
        unpack_inputs(["k10", "k100", "r100", "r100cd", "r100m", "m1"])
        bench = ["target/bench/k10.rs", "target/bench/k100.rs"]
        self.all = files("tests/run*/*.rs", *chapters, "tests/lifetimes/good/*.rs", "tests/run_files/*", "tests/panic/*.rs", "tests/core/*.rs") + bench
        self.big = [f"target/bench/{x}.rs" for x in ("r100", "r100cd", "r100m", "m1")]
        self.rejects = files("tests/reject*/*.rs", "tests/reject_files/*")
        # 08_mul_usize is rejected where `usize` has 32 bits.
        foreign = re.compile(r"tests/run_(libc|linux|freebsd)/|tests/panic/08_mul_usize\.rs")
        self.wasm = [f for f in self.all if not foreign.match(f)]
        elsewhere = re.compile(r"tests/run_(linux|freebsd)/" if HOST == MAC else r"tests/run_freebsd/")
        self.here = [f for f in self.all if not elsewhere.match(f)]

    def counts(self):
        return {"rejects": len(self.rejects), "tests": len(self.here), "wasm": len(self.wasm)}

    def faults(self):
        """What is wrong with the lists themselves."""
        found = [f"MISSING {f} (for target/bench see bench/inputs/README.md)"
                 for f in {*self.all, *self.big, *self.rejects} if not is_there(f)]
        for name, count in self.counts().items():
            if count < COUNTS[name]:
                found.append(f"{name}: only {count} tests, there were {COUNTS[name]}")
        return found + [f"{d} is run by nobody" for d in self.directories_without_a_step()]

    def directories_without_a_step(self):
        """Every directory of tests must be in a list, or be named here because a step of its own has it."""
        own = {"bigtree", "creep", "crates", "crates_err", "procmac", "cargo", "cargo_macros", "harness", "unwind", "realstd", "upstream", "said_warnings", "polonius", "loans", "invariants", "all_errors",
               "engine",  # by hand: it needs the plans and sources of real builds that lie on simbox
               "facts"}  # by hand: tests/facts/facts.py builds 11 crates with rustc's own library, too
        own |= {f"spec_{x}{e}" for x in ("files", "privacy", "cfg") for e in ("", "_err")}
        own |= {f"spec_{x}_err" for x in ("closures", "drop", "macros", "traits")}
        # tests/lifetimes/bad is not run: only a borrow checker rejects those.
        known = {f.split("/")[1] for f in self.all + self.rejects}
        return [d for d in files("tests/*/") if d.split("/")[1] not in own | known and d != "tests/__pycache__/"]


# ---- the compilers ----

class Setup:
    """The compilers that are tested, in a directory that goes away, and the environment of the test scripts."""

    def __init__(self, pgo, folder, landing=False):
        self.folder, self.landing = folder, landing
        self.pgo = pgo
        self.compiler = f"{folder}/derust"
        self.targets = []
        self.jobs = int(os.environ.get("CORES") or os.environ.get("JOBS") or 4)
        self.at_once = max(2, self.jobs // 3)
        self.environment = dict(os.environ, RUSTUP_AUTO_INSTALL="0", RUSTC_BOOTSTRAP="1", DERUST_CACHE=f"{folder}/std",
                                ASSERTS_CACHE=f"{folder}/std-asserts", JOBS=str(max(2, self.jobs // 2)))
        self.environment.pop("REMOTE", None)
        self.environment.setdefault("ORACLE", f"{main_checkout()}/target/oracle")

    def shell(self, command, limit=True, **more):
        begin = f"ulimit -t {CPU_SECONDS}; " if limit else ""
        # From a file, as the names of all tests are too long for one argument: Linux allows 128 KB.
        with tempfile.NamedTemporaryFile("w", dir=self.folder, prefix="step-", suffix=".sh") as script:
            script.write(begin + command + "\n")
            script.flush()
            return subprocess.run(["bash", script.name], env=dict(self.environment, **more), text=True,
                                  errors="replace", stdout=subprocess.PIPE, stderr=subprocess.STDOUT)

    def build(self):
        """The compiler, the one with assertions and the unit tests, each in a directory of its own, so at the same time."""
        compiler = "tools/pgo.sh" if self.pgo else "cd core && cargo build --release"
        builds = [("compiler", compiler), ("unit tests", f"cd core && export CARGO_TARGET_DIR=$PWD/target/unit && {UNIT}"),
                  ("compiler with assertions", "tests/asserts.sh --build")]
        builds = [b for b in builds if not (b[0] == "compiler" and os.environ.get("DERUST") or b[0] == "compiler with assertions" and os.environ.get("ASSERTS"))]
        # In a new tree each cargo would make this folder and move it over that of the others.
        os.makedirs("core/target", exist_ok=True)
        commands = [together.Command(name, ["bash", "-c", text], f"{self.folder}/build-{i}.txt", environment=self.environment)
                    for i, (name, text) in enumerate(builds)]
        # Without a compiler nothing can go on, so the first that fails ends the others.
        failed = together.run(commands, is_built, tell_build)
        if failed:
            print(first_errors(failed.output()))
        return failed is None

    def timed(self, command):
        started = time.time()
        return self.shell(command, limit=False), time.time() - started

    def prepare(self):
        """Copies the compiler, so that a build meanwhile does no harm, and has all images of the library made before there is any limit."""
        shutil.copy(os.environ.get("DERUST") or ("target/pgo/core/derust-pgo" if self.pgo else "core/target/release/derust"), self.compiler)
        if os.environ.get("ASSERTS"):
            os.makedirs("core/target/asserts/debug", exist_ok=True)
            shutil.copy(os.environ["ASSERTS"], "core/target/asserts/debug/derust")
        self.targets = self.shell(f"{self.compiler} --print target-list").stdout.split()
        with_assertions = f"DERUST_CACHE={self.folder}/std-asserts core/target/asserts/debug/derust --make-std {HOST} {WASM}"
        done, seconds = self.timed(f"{self.compiler} --make-std {' '.join(self.targets)} && {with_assertions}")
        print(f"images of the library: {seconds:.0f} s", flush=True)
        if done.returncode != 0:
            print(done.stdout[-3000:])
        return done.returncode == 0


def is_built(command):
    return together.ended_well(command) and "warning: unused" not in command.output()


def tell_build(command, good):
    print(f"{'built: ' if good else 'BUILD FAILED: '}{command.name}, {command.seconds:.0f} s", flush=True)


def main_checkout():
    done = subprocess.run(["git", "rev-parse", "--git-common-dir"], capture_output=True, text=True)
    return os.path.abspath(os.path.dirname(done.stdout.strip() or ".git") or ".")


def first_errors(text):
    lines = text.splitlines()
    at = [i for i, line in enumerate(lines) if re.match(r"error|warning: unused|.*panicked|.*FAILED|BUILD", line)]
    return "\n".join(line for i in at[:3] for line in lines[i:i + 9]) or text[-2000:]


# ---- the steps ----

class Steps:
    """[(name, command, more environment)]. Every command fails by itself if something is wrong."""

    def __init__(self, setup, tests):
        self.setup, self.tests = setup, tests
        self.compiler = setup.compiler
        self.jobs = setup.environment["JOBS"]
        self.list = []
        self.programs()
        self.outputs()
        self.rejected()
        self.assertions()
        self.code_of_images()
        self.libraries()
        self.single_scripts()
        self.fuzzers()

    def add(self, name, command, **environment):
        self.list.append((name, command, environment))

    def programs(self):
        """Programs that do the same as with rustc."""
        here, wasm = shlex.join(self.tests.here), shlex.join(self.tests.wasm)
        for name, options in [("", ""), ("-noopt", "-C opt=-all"), ("-O", "-O"), ("-asserts", ASSERTS)]:
            self.add(f"run{name}", f"tests/target.sh {self.compiler} {HOST} {here}", FLAGS=options)
            self.add(f"run-wasm{name}", f"tests/target.sh {self.compiler} {WASM} {wasm}", FLAGS=options)
        # Without the places of panics, which on wasm are in globals. One reads them.
        quiet = shlex.join(without_places(self.tests.wasm))
        self.add("run-wasm-quiet", f"tests/target.sh {self.compiler} {WASM} {quiet}", FLAGS="--no-panic-messages")
        for name, options in [("", ""), ("-O", " -O"), ("-asserts", " " + ASSERTS)]:
            self.add(f"messages{name}", f"tests/messages.sh '{self.compiler}{options}'")
            self.add(f"messages-wasm{name}", f"tests/messages.sh '{self.compiler}{options}' {WASM} wasmtime")
            self.add(f"unwind{name}", f"tests/unwind.sh '{self.compiler}{options}'")
        # Panics that end the program at once.
        ending = files("tests/panic/*.rs", "tests/run_drop/*.rs", "tests/run_closures/*.rs", "tests/run_async/*.rs")
        self.add("run-panic-abort", f"tests/target.sh {self.compiler} {HOST} {shlex.join(ending)}", FLAGS="-C panic=abort")
        for name, options in [("", ""), ("-O", PLAIN)]:
            self.add(f"realtests{name}", f"tools/realtests.sh {self.compiler}", FLAGS=options)
            for_wasm = [f for f in files("tests/realstd/*.rs") if not re.search("unwind|poison|weak_math", f)]
            self.add(f"realstd-wasm{name}", f"tests/target.sh {self.compiler} {WASM} {shlex.join(for_wasm)}", FLAGS=options)
        self.add("wasm-without-wasi", f"tests/realstd/wasm.sh {self.compiler}")

    def outputs(self):
        """The same output for every number of threads, every cut of the source and every order."""
        everything = shlex.join(self.tests.all + self.tests.big)
        for target in self.setup.targets:
            self.add(f"hashes-{target}", f"python3 tools/hashes.py {self.compiler} -t {target} {everything}")
            self.add(f"hashes-O-{target}", f"python3 tools/hashes.py {self.compiler} -j 1,2,8 -t {target} -O {everything}")
        for target in (MAC, LINUX, WASM, FREEBSD):
            command = f"python3 tests/crates.py tests/crates -j {self.jobs} --target {target} --hash {self.compiler}"
            self.add(f"hashes-crates-{target}", command)
        self.add("reproducible", f"tests/reproducible.sh {self.compiler} tests/core/*.rs tests/run_surface/*.rs")
        self.add("tree-of-files", f"tests/tree_of_files.sh {self.compiler} target/bench/r100.rs")
        lists = files("tests/run_traits/*.rs", "tests/run_surface/*.rs", "tests/run_closures/*.rs")
        self.add("crowds", f"tests/crowds.sh {self.compiler} {shlex.join(lists)}")

    def rejected(self):
        """Programs with an error, and that it is told in the right way."""
        self.add("rejects", only_ok(f"tests/reject.sh {self.compiler} {shlex.join(self.tests.rejects)}", len(self.tests.rejects)))
        crowds = files("tests/reject/crowd_*.rs")
        compiler = f"{self.compiler} -Z crowd-items=0 -Z crowd-impls=0"
        self.add("rejects-crowds", only_ok(f"tests/reject.sh '{compiler}' {shlex.join(crowds)}", len(crowds)), NO_ORACLE="1")
        for chapter in ("closures", "drop", "macros", "traits"):
            self.add(f"spec-{chapter}-err", f"bash tests/spec_{chapter}_err/check.sh {self.compiler}")
        for chapter in ("files", "privacy", "cfg", "files_err", "privacy_err", "cfg_err"):
            self.add(f"spec-{chapter}", f"bash tests/spec_{chapter}/check.sh -j {self.jobs} {self.compiler}")

    def assertions(self):
        """The compiler with its assertions, built by Setup.build."""
        some = shlex.join(self.tests.rejects + files("tests/spec_cfg/*.rs", "tests/spec_privacy/*.rs", "tests/spec_*_err/*"))
        self.add("asserts-rejects", f"tests/asserts.sh {some}", BUILT="1")
        for name, options in [("", ""), ("-O", " -O"), ("-wasm", f" --target {WASM}")]:
            self.add(f"asserts{name}", f"tests/asserts.sh {shlex.join(self.tests.here)}", BUILT="1", FLAGS=options, MADE=str(COUNTS["wasm" if WASM in options else "tests"]))
        # A table that is read with a wrong number mostly gives something harmless, and a crash only now and then. Real code finds more of these than our tests.
        compiler, images = os.path.abspath("core/target/asserts/debug/derust"), f"{self.setup.folder}/std-asserts"
        self.add("asserts-bigtree", f"python3 tools/bigtree.py {compiler} -j {self.jobs}", limit=False, DERUST_CACHE=images)
        self.add("asserts-trees", f"python3 tools/realcrates.py {compiler} --trees -j {self.jobs}", limit=False, DERUST_CACHE=images)

    def code_of_images(self):
        """The same bytes with the code of the library that is in its image and without."""
        for options in IMAGE_OPTIONS:
            name = re.sub(r"--target |-C |--", "", options).replace(" ", "-").replace("=", "-")
            command = f"tools/precompiled.py -j {self.jobs} {self.compiler} {shlex.join(self.tests.all)} -- {options}"
            self.add(f"precompiled-{name}", command)
        for name, options in [("", ""), ("-O", PLAIN)]:
            self.add(f"precompiled-realstd{name}", f"tools/precompiled.py -j {self.jobs} {self.compiler} tests/realstd/*.rs -- {options}")
        self.add("std-images", f"python3 tests/std_images.py {self.compiler}")
        self.add("std-bodies", f"python3 tests/std_bodies.py {self.compiler}")
        self.add("large-counts", f"python3 tests/large_counts.py {self.compiler}")
        self.add("large-frames", f"python3 tests/large_frames.py {self.compiler}")
        self.add("one-go", f"python3 tests/one_go.py {self.compiler}")
        self.add("loans", f"python3 tests/loans.py {self.compiler}")
        self.add("invariants", f"python3 tests/invariants.py {self.compiler}")
        self.add("polonius", f"python3 tests/polonius.py {self.compiler}")
        self.add("all-errors", f"python3 tests/all_errors.py {self.compiler}")
        self.add("slow-constants", f"python3 tests/slow_constants.py {self.compiler}")
        self.add("many-crates", f"python3 tests/many_crates.py {self.compiler}")
        self.add("makers", f"python3 tests/makers.py {self.compiler}")
        # It starts so many processes that it needs more than CPU_SECONDS itself; each of them has a limit of its own.
        self.add("both-ways", f"python3 tests/both_ways.py {self.compiler} --jobs {self.jobs}", limit=False)
        if shutil.which("wasmtime"):
            self.add("both-ways-wasm", f"python3 tests/both_ways.py {self.compiler} --jobs {self.jobs} --target {WASM} --every 11", limit=False)
        # Many crates in one process, as docs/design/engine.md says.
        asserting = f"DERUST_CACHE={self.setup.folder}/std-asserts python3 tests/projects.py core/target/asserts/debug/derust"
        plan = lambda name: f"--plan {os.path.expanduser('~/src/derust/target/plans')}/{name}.plan"  # of real projects, made from what cargo calls
        self.add("projects", f"python3 tests/projects.py {self.compiler} 10 && python3 tests/projects.py {self.compiler} 4 {plan('just')}", limit=False)
        self.add("projects-asserts", f"{asserting} 3 && {asserting} 2 {plan('ripgrep')}", limit=False)
        # These ask nothing of the compiler. The small tests of the first were built with the unit tests.
        self.add("core-traits", "CARGO_TARGET_DIR=$PWD/core/target/unit python3 core/traits/check.py", limit=False)
        self.add("core-traits-full", "CARGO_TARGET_DIR=$PWD/core/target/unit python3 core/traits/check.py --full", limit=False)
        self.add("trait-edits", "CARGO_TARGET_DIR=$PWD/core/target/edits python3 core/traits/edits/check.py", limit=False)
        self.add("trait-edits-long", "CARGO_TARGET_DIR=$PWD/core/target/edits python3 core/traits/edits/check.py --long", limit=False)
        self.add("facts-of-crates", f"python3 tests/facts/facts.py {self.compiler}", limit=False)
        self.add("declared", f"python3 tests/facts/declared.py {self.compiler}", limit=False)
        self.add("growth-of-drops", f"python3 tests/growth_of_drops.py {self.compiler}", limit=False)
        # The compiler has to compile itself. What it then is, `selfhost` compares, which takes minutes.
        self.add("itself", "cargo build --locked --manifest-path core/Cargo.toml && target/itself/debug/derust --version", limit=False, RUSTC=self.compiler, CARGO_TARGET_DIR=os.path.abspath("target/itself"))
        if os.environ.get("OLD"):
            some = "--every 20" if self.setup.landing else ""
            self.add("same-output", f"python3 tools/samebytes.py {os.environ['OLD']} {self.compiler} -j {self.jobs} {some}", limit=False)

    def libraries(self):
        """Programs of several crates, and every test once more as a library with a program on top."""
        chapters = files("tests/spec_cfg/*.rs", "tests/spec_privacy/*.rs", "tests/spec_files/*/")
        for name, target, tests in [("", HOST, self.tests.here + chapters), ("-wasm", WASM, self.tests.wasm)]:
            for folder in ("crates", "crates_err"):
                command = f"python3 tests/crates.py tests/{folder} -j {self.jobs} --target {target} {self.compiler}"
                self.add(f"{folder}{name}", command)
            self.add(f"split{name}", f"python3 tools/split.py {self.compiler} --target {target} -j {self.jobs} {shlex.join(tests)}", limit=False)
        self.add("procmac", f"python3 tests/procmac.py {self.compiler}")
        self.add("procmac-fuzz", f"python3 tools/pmfuzz.py {self.compiler} -n 150 -j {self.jobs}")
        # Those whose sources are in the registry of cargo.
        self.add("realcrates", f"python3 tools/realcrates.py {self.compiler} -j {self.jobs}")
        self.add("realcrates-O", f"python3 tools/realcrates.py {self.compiler} -O -j {self.jobs}")
        # And with all that they need, as cargo builds them.
        self.add("trees", f"python3 tools/realcrates.py {self.compiler} --trees -j {self.jobs}", limit=False)
        # Their own tests, of a few crates.
        # They set limits of their own: a crate may take longer than a test, and so may the library made by a debug compiler.
        # Foreign code only runs shut in, for which Linux needs bwrap.
        shut_in = sys.platform == "darwin" or shutil.which("bwrap")
        run = f"python3 tools/cratetests.py {self.compiler} --quick -j {self.jobs}"
        self.add("cratetests", run if shut_in else "echo NOT RUN: no bwrap here, and foreign code only runs shut in", limit=False)
        self.add("cargo", f"bash tests/cargo.sh {self.compiler}")
        # It starts two compilers for each of 18,000 tests, and so needs more than CPU_SECONDS itself.
        self.add("skipcheck-upstream", f"python3 tools/skipcheck.py {self.compiler} --upstream", limit=False)
        # They build the trial of core/facts, and one process of it takes all cores for a while.
        self.add("facts", "python3 tools/facts.py --short", limit=False)
        self.add("facts-long", "python3 tools/facts.py", limit=False)
        self.add("selfhost", f"python3 tools/selfhost.py {self.compiler} -j {self.jobs}", limit=False)
        self.add("damage", f"python3 tests/damage.py {self.compiler} 200")

    def fuzzers(self):
        """Short runs, with other programs each day."""
        seed = int(time.time()) // 86400 * 1000
        for name, options in [("", ""), ("-O", "-O")]:
            more = f"--flags={options} -j {self.jobs} -n 24 -s {seed}"
            for mode in ("-g", "-d"):
                self.add(f"latefuzz{mode}{name}", f"python3 tools/latefuzz.py {self.compiler} {mode} {more}")
            for tool in ("armfuzz", "tempfuzz"):
                self.add(f"{tool}{name}", f"python3 tools/{tool}.py {self.compiler} {more}")

    def single_scripts(self):
        for _, name, command in scripts(self.compiler):
            self.add(name, command)


def scripts(compiler):
    """[(quick or full, name of the step, command)] of tests/scripts.txt"""
    if not os.path.exists("tests/scripts.txt"):
        sys.exit("tests/scripts.txt is missing: merge the newest batch or main first")
    with open("tests/scripts.txt") as f:
        lines = [line.strip().split(" ", 2) for line in f if line.strip() and not line.startswith("#")]
    return [(when, name, command.replace("{cc}", compiler)) for when, name, command in lines]


def only_ok(command, count):
    """For scripts that print a line for each file: `count` must begin with `ok` or with `NOT RUN`, which are counted apart. All others are shown."""
    return (f"out=$({command}); grep -vE '^(ok|NOT RUN) ' <<< \"$out\"; n=$(grep -c '^ok ' <<< \"$out\"); not=$(grep -c '^NOT RUN ' <<< \"$out\"); "
            f"echo \"$n of {count} ok\"; [ $not = 0 ] || echo \"NOT RUN: $not of {count}, as $(grep -m1 '^NOT RUN ' <<< \"$out\" | sed 's/^[^:]*: //')\"; "
            f"[ $n != 0 ] && [ $((n + not)) = {count} ]")


# ---- running them ----

def rank(name):
    """Where a step stands: those of LONG first, in that order."""
    return next((i for i, begin in enumerate(LONG) if name.startswith(begin)), len(LONG))


def crashes(file):
    """What compilers with DERUST_STRICT have written there."""
    if not os.path.exists(file):
        return ""
    with open(file, errors="replace") as f:
        text = f.read()
    os.remove(file)
    return f"FAILED: the compiler has crashed {text.count('CRASH ')} times, which it may have hidden\n{text}\n"


def run_step(setup, step):
    """(name, passed, seconds, output)"""
    name, command, environment = step
    started = time.time()
    file = os.path.abspath(f"{setup.folder}/crashes-{name}")
    done = setup.shell(command, **{"DERUST_STRICT": file, **environment})
    crashed = crashes(file)
    if crashed:
        done = subprocess.CompletedProcess(done.args, 1, crashed + done.stdout)
    seconds = time.time() - started
    passed, said = done.returncode == 0, ""
    if not passed:
        passed, said = known_faults.verdict(name, done.stdout, setup.known)
    elif not ran_nothing(done.stdout):
        said = "".join(f"mended, take it out of tests/known_faults.txt: {fault}\n" for fault in sorted(setup.known.get(name, ())))
    state = "NOT RUN" if ran_nothing(done.stdout) else "ok" if done.returncode == 0 else "KNOWN" if passed else "FAILED"
    shown = done.stdout if setup.all_output else shorter(done)
    print(f"{name}: {state}, {seconds:.0f} s\n" + "".join(f"    {x}\n" for x in (said + shown).splitlines()), end="", flush=True)
    return name, passed, seconds, done.stdout, state


def ran_nothing(output):
    """Did a step that did not fail say only `NOT RUN`? It has not passed either."""
    lines = output.splitlines()
    return bool(lines) and all(x.startswith("NOT RUN") for x in lines)


# What must not get lost of a step that passed.
WORTH_SAYING = re.compile(r"WORSE|better: |NOT RUN|NOT COMPARED|not compared|no longer different|NOW AND THEN|WARNING")


def shorter(done):
    """What is shown of a step: of one that passed the last lines and those worth saying, of one that failed the first and the last."""
    lines = [x[:400] for x in done.stdout.splitlines()]
    if done.returncode == 0:
        lines = [x for x in lines[:-3] if WORTH_SAYING.search(x)][:20] + lines[-3:]
    elif len(lines) > 60:
        lines = lines[:40] + ["..."] + lines[-20:]  # a traceback says at its end what is wrong
    return "".join(f"{x}\n" for x in lines)


def run_steps(setup, steps):
    with concurrent.futures.ThreadPoolExecutor(setup.at_once) as pool:
        return list(pool.map(lambda s: run_step(setup, s), sorted(steps, key=lambda s: rank(s[0]))))


def write_hashes(results, path):
    """In an order that is the same on every machine."""
    lines = [x for _, _, _, output, _ in results for x in output.splitlines() if x.startswith("hash ")]
    with open(path, "w") as f:
        f.write("".join(x + "\n" for x in sorted(lines)))


def report_not_run(outputs):
    """A test that lacks a tool or is not for this machine says `NOT RUN: why`: those are named at the end, whatever else went well."""
    lacking = [(name, line) for name, output in outputs for line in output.splitlines() if "NOT RUN" in line[:60]]
    for name, line in lacking:
        print(f"{name}: {line[:200]}")


def report(results, started):
    report_not_run([(name, output) for name, _, _, output, _ in results])
    slowest = sorted(results, key=lambda r: -r[2])
    print("seconds:", ", ".join(f"{name} {seconds:.0f}" for name, _, seconds, _, _ in slowest))
    failed = [name for name, passed, _, _, _ in results if not passed]
    known = [name for name, _, _, _, state in results if state == "KNOWN"]
    if known:
        print(f"{len(known)} steps fail, but only as tests/known_faults.txt says: {' '.join(known)}")
    idle = [name for name, passed, _, output, _ in results if passed and ran_nothing(output)]
    print(f"{len(results) - len(failed) - len(idle) - len(known)} of {len(results)} steps passed, {len(known)} fail as listed, {len(failed)} fail otherwise, {len(idle)} did not run, {time.time() - started:.0f} s in all")
    for name in failed:
        print(f"FAILED: {name}; alone: tools/check.py --only {name}")
    return not failed


def steps_of(setup, tests, args):
    steps = Steps(setup, tests).list
    # A name that is no longer there must not go missing without a word. Some steps are only where what they need is.
    unknown = set(LANDING) - {s[0] for s in steps} - {"same-output", "both-ways-wasm"}
    if unknown:
        sys.exit(f"check.py: LANDING names steps that are not there: {', '.join(sorted(unknown))}")
    landing = {*LANDING, *(name for when, name, _ in scripts(setup.compiler) if when == "quick")}
    return [s for s in steps if any(part in s[0] for part in args.only.split(",")) and (not args.landing or s[0] in landing)]


def check(args, folder):
    started = time.time()
    tests = Tests()
    faults = tests.faults()
    if faults and not args.list:
        print("the lists of tests are wrong, nothing was run:", *faults, sep="\n    ")
        return False
    setup = Setup(args.pgo, folder, args.landing)
    if args.list:
        for name, command, _ in steps_of(setup, tests, args):
            print(f"{name}: {' '.join(command.split())[:200]}")
        sys.exit()
    setup.all_output, setup.known = args.all_output, known_faults.known()
    if not setup.build() or not setup.prepare():
        return False
    steps = steps_of(setup, tests, args)
    print(f"{len(steps)} steps, {setup.at_once} at once, begin after {time.time() - started:.0f} s", flush=True)
    results = run_steps(setup, steps)
    if args.hashes:
        write_hashes(results, args.hashes)
    return report(results, started) and bool(steps)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--only", default="")
    parser.add_argument("--landing", action="store_true")
    parser.add_argument("--pgo", action="store_true")
    parser.add_argument("--hashes")
    parser.add_argument("--counts", action="store_true")
    parser.add_argument("--list", action="store_true")
    parser.add_argument("--all-output", action="store_true", help="all that the steps say, for tools/known_faults.py")
    parser.add_argument("--faults", action="store_true", help="only look whether every directory of tests is in a list")
    args = parser.parse_args()
    os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
    if args.counts:
        print(Tests().counts())
        return 0
    if args.faults:
        print(*Tests().faults(), sep="\n")
        return 1 if Tests().faults() else 0
    with tempfile.TemporaryDirectory() as folder:
        good = check(args, folder)
    print("all checks passed" if good else "CHECK FAILED")
    return 0 if good else 1


if __name__ == "__main__":
    sys.exit(main())

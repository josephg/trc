#!/usr/bin/env python3
"""Do the tests of real crates pass when derust compiles them?

    tools/cratetests.py COMPILER [CRATE..]     crates of tests/cratetests.txt, or these
        -O            with --release
        --target wasm32-wasip1    the tests in src/ and tests/, run by wasmtime; the list is about the host and not read
        --lints FLAGS what RUSTFLAGS is instead of --cap-lints=allow: `--lints=` for the levels of the crate itself,
                      `--lints=-Dwarnings`; what rustc then denies does not count
        -j N          crates at the same time (4)
        -v            each test that fails, with the end of what it said
        --quick       only the crates that the list marks with `quick`
        --sample      only those that the scoreboard counts (tools/scores.py)
        --update      writes the results into the list
        --list        like --update, with all crates of tests/realcrates.txt and tests/realtrees.txt: those that
                      have tests come into the list
        --keep DIR    works in DIR and leaves it there

The tests in src/ and tests/ of each crate and the examples in its documentation, as `cargo test` builds them, once with rustc and once with COMPILER. Only a
test that passes with rustc counts. One that fails with COMPILER is run again by itself, and again with rustc, so that
tests that fail now and then do not count either.

Nothing is fetched: cargo is offline. Dev-dependencies and optional ones that the registry ($CARGO_HOME) does not have are
taken out of the copy of the crate's Cargo.toml, and what then does not compile with rustc is left out.

The tests are programs of others: they run without network, may write only in a directory that is deleted afterwards, and
have limits for time and memory. No text of a crate is kept in the repository.
"""
import argparse
import collections
import concurrent.futures
import functools
import glob
import json
import os
import re
import resource
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import tomllib
import rustversion  # rustc of the version that we follow
import scores

os.environ.setdefault("DERUST_STRICT", "1")  # a crash that is caught is a crash
os.environ.setdefault('DERUST_BORROWCK', 'no')  # tests/borrowck.py has the tests of the borrow checker

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LIST = os.path.join(ROOT, "tests/cratetests.txt")
HEAD = """\
# Real crates whose own tests run with derust: see tools/cratetests.py. In each line: the crate, its version, how many
# of its tests pass with rustc, how many of these with derust, the same two with -O, and `quick` for the full check.
"""
CARGO_HOME = os.environ.get("CARGO_HOME", os.path.expanduser("~/.cargo"))
RUSTUP_HOME = os.environ.get("RUSTUP_HOME", os.path.expanduser("~/.rustup"))
# Where derust has the compiled library.
CACHE = os.environ.get("DERUST_CACHE", os.path.expanduser("~/Library/Caches/derust" if sys.platform == "darwin" else "~/.cache/derust"))
OUTCOME = re.compile(r"(?m)^test (.+?)(?: - should panic)? \.\.\. (ok|FAILED|ignored)")
# Cargo asks the compiler about itself; derust answers little of that.
WRAPPER = """\
#!/bin/bash
case " $* " in *" -vV "*) exec rustc "$@";; esac
exec "$DERUST" "$@"
"""
HOST = re.search(r"host: (\S+)", subprocess.run(["rustc", "-vV"], capture_output=True, text=True).stdout)[1]
# What cargo says of a package that is not there.
MISSING = re.compile(r"no matching package named `([^`]+)`|requirement `([\w-]+) =|failed to download `([\w-]+) v|"
                     r"required by package `([\w-]+) v|dependency `([\w-]+)")
# What rustdoc calls to compile an example: all but the examples is what derust has compiled.
BUILDER = """\
#!/usr/bin/env python3
import json, os, re, sys
arguments = []
for argument in sys.argv[1:]:
    if argument.startswith("@"):
        with open(argument[1:]) as f:
            arguments += f.read().splitlines()
    else:
        arguments.append(argument)
with open(os.environ["PAIRS"]) as f:
    pairs = json.load(f)
for old, new in pairs.items():
    arguments = [x.replace(old, new) for x in arguments]
os.execv(os.environ["DERUST"], ["derust", *arguments])
"""
BUILD_SECONDS = 900
RUN_SECONDS = 120  # a test program of ours, or TIMES what rustc's took if that is more
CRASHES = 25  # so many tests that crash are looked behind in a program
ONLY_OURS = "ONLY WITH OURS: "  # before what is told of a test that fails too seldom to be called wrong, but never with rustc
MORE = 5  # a test that fails so many times more often with ours, of 20 or 60 runs, is wrong: 5 of 20 against none is chance in one of twenty cases
COUNT_SECONDS = 240  # for counting one test; then what has been counted decides
ALONE_SECONDS = 60  # one test by itself
MOST = 300  # one of rustc's
TIMES = 5
SLOW = 2  # so many times the time of rustc's program is told, if it is more than SLOW_SECONDS
SLOW_SECONDS = 3
# A Mac is somebody's desk: less at once there, and tests that never end stop sooner.
MAC = sys.platform == "darwin"
CPU_SECONDS = 20 if MAC else 300
CARGO_JOBS = os.environ.get("CARGO_JOBS", "1" if MAC else "4")
# Of address space, not of what is used: skim's tests reserve more than 16 GB for their threads.
MEMORY = (8 if MAC else 32) << 30
DOC = "documentation"
WASMTIME = shutil.which("wasmtime")
MANY = 40  # so many tests at most are run by themselves


def limits(memory=MEMORY, seconds=CPU_SECONDS):
    resource.setrlimit(resource.RLIMIT_CPU, (seconds, seconds + 5))  # the first is SIGXCPU, which nothing else sends; at the second it would be SIGKILL
    if sys.platform == "linux":
        resource.setrlimit(resource.RLIMIT_AS, (memory, memory))


def run_limited(command, seconds, **options):
    """`subprocess.run` that captures the output, and what was said until the limit too."""
    with subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, errors="replace", stdin=subprocess.DEVNULL, **options) as process:
        try:
            out, said = process.communicate(timeout=seconds)
        except BaseException as problem:
            process.kill()
            if isinstance(problem, subprocess.TimeoutExpired):
                problem.output = process.communicate()[0]
            raise
        return subprocess.CompletedProcess(command, process.returncode, out, said)


@functools.cache
def toolchain():
    return subprocess.run(["rustc", "--print", "sysroot"], capture_output=True, text=True, check=True).stdout.strip()


def sandboxed(command, directory, readable=()):
    """`command` without network, and with no place to write but `directory`. On Linux it does not see the home directory, but `readable` in it."""
    if sys.platform == "darwin":
        rules = f"""(version 1)(allow default)(deny network*)(deny file-write*)
            (allow file-write* (subpath "{os.path.realpath(directory)}") (literal "/dev/null") (literal "/dev/tty"))"""
        return ["sandbox-exec", "-p", rules, *command]
    home = os.path.expanduser("~")
    shown = [x for path in (f"{home}/.rustup", *readable) if os.path.exists(path) for x in ("--ro-bind", path, path)]
    return ["bwrap", "--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp", "--tmpfs", home, *shown,
            "--bind", directory, directory, "--unshare-net", "--unshare-pid", "--die-with-parent", *command]


# ---- the copy of a crate ----


def unpack(crate, directory):
    """The sources of `crate` in `directory`; false if the registry does not have it."""
    archive = next(iter(glob.glob(f"{CARGO_HOME}/registry/cache/*/{crate}.crate")), None)
    if not archive:
        return False
    os.makedirs(directory)
    subprocess.run(["tar", "xzf", archive, "-C", directory, "--strip-components", "1"], check=True)
    # Its own choice of versions, compiler and options would ask for what is not here.
    for name in ("Cargo.lock", "rust-toolchain", "rust-toolchain.toml"):
        if os.path.exists(f"{directory}/{name}"):
            os.remove(f"{directory}/{name}")
    shutil.rmtree(f"{directory}/.cargo", ignore_errors=True)
    manifest = f"{directory}/Cargo.toml"
    with open(manifest) as f:
        tables = re.split(r"(?m)^(?=\[)", f.read())
    # Not every crate has the files of all its tests in the registry.
    paths = [re.match(r'\[\[(?:test|bench|example)\]\](?:\n.*)*?\npath = "([^"]+)"', table) for table in tables]
    text = "".join(table for table, path in zip(tables, paths) if not path or os.path.exists(f"{directory}/{path[1]}"))
    with open(manifest, "w") as f:
        f.write(text if "workspace" in tomllib.loads(text) else text + "\n[workspace]\n")
    return True


def without_dependency(text, name):
    """The manifest `text` without the dependency on the package `name`, which is only for tests or optional, and without the features that ask for it;
    or None if there is none. A manifest of the registry has a table for each dependency."""
    kept, gone = [], []
    for table in re.split(r"(?m)^(?=\[)", text):
        named = re.match(r"\[(?:target\..*\.)?((?:dev-|build-)?dependencies)\.\"?([\w-]+)\"?\]", table)
        package = re.search(r'(?m)^package = "([^"]+)"', table)
        spare = named and (named[1] == "dev-dependencies" or re.search(r"(?m)^optional = true", table))
        if spare and name in (named[2], package and package[1]):
            gone.append(named[2])
        else:
            kept.append(table)
    if not gone:
        return None
    asked = rf'"(?:dep:)?(?:{"|".join(map(re.escape, gone))})(?:\??/[^"]*)?",?\s*'
    return "".join(re.sub(asked, "", x) if x.startswith("[features]") else x for x in kept)


class Project:
    """A crate, built by cargo in a directory of its own with one of the compilers."""

    examples_in_documentation = True

    def __init__(self, crate, directory, compiler, args):
        self.crate, self.directory, self.compiler = crate, directory, compiler
        self.options = [*(["--release"] if args.O else []), *(["--target", args.target] if args.target else [])]
        self.wasm = bool(args.target)
        self.documented = False
        self.allowed = {}  # {test program: seconds}, if other than usual
        self.skips = {}  # {test program: tests that rustc's dies of or hangs in}, never run
        self.dropped = []  # dependencies that are not here
        self.sources = f"{directory}/source"
        self.target = f"{directory}/{'rustc' if compiler == 'rustc' else 'derust'}{'-release' if args.O else ''}"
        wrapper, self.builder = f"{directory}/wrapper", f"{directory}/builder"
        for path, text in ((wrapper, WRAPPER), (self.builder, BUILDER)):
            with open(path, "w") as f:
                f.write(text)
            os.chmod(path, 0o755)
        self.environment = {
            **os.environ,
            "CARGO_NET_OFFLINE": "true",
            "CARGO_TERM_COLOR": "never",
            "CARGO_TARGET_DIR": self.target,
            "CARGO_INCREMENTAL": "0",
            "CARGO_PROFILE_DEV_DEBUG": "0",
            "CARGO_PROFILE_TEST_DEBUG": "0",
            # On wasm cargo wants to read the warnings about kinds of crates that there are not.
            "RUSTFLAGS": args.lints or "" if self.wasm or args.lints is not None else "--cap-lints=allow",
            "RUSTUP_AUTO_INSTALL": "0",
            "DERUST": compiler,
            "RUSTC": "rustc" if compiler == "rustc" else wrapper,
        }
        self.environment.pop("RUSTC_WRAPPER", None)

    def cargo(self, *arguments):
        """Its exit code, output and messages. What takes too long is ended with all that it started."""
        cargo = subprocess.Popen(["cargo", *arguments], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, errors="replace",
                                 cwd=self.sources, env=self.environment, stdin=subprocess.DEVNULL, start_new_session=True)
        try:
            out, said = cargo.communicate(timeout=BUILD_SECONDS)
        except subprocess.TimeoutExpired:
            os.killpg(cargo.pid, signal.SIGKILL)
            cargo.communicate()
            return 1, "", f"error: more than {BUILD_SECONDS} s"
        return cargo.returncode, out, said

    def users_of(self, name):
        """The packages through which this crate needs the package `name`, nearest to that first, from Cargo.lock."""
        path = f"{self.sources}/Cargo.lock"
        if not os.path.exists(path):
            return []
        with open(path, "rb") as f:
            packages = tomllib.load(f)["package"]
        found = [name]
        for user in found:
            found += {p["name"] for p in packages if any(d.split()[0] == user for d in p.get("dependencies", []))} - set(found)
        return found

    def drop_dependency(self, names):
        """Takes the first of `names` that the crate can do without out of the manifest. Was there one?"""
        manifest = f"{self.sources}/Cargo.toml"
        with open(manifest) as f:
            text = f.read()
        for name in names:
            less = without_dependency(text, name)
            if less:
                with open(manifest, "w") as f:
                    f.write(less)
                self.dropped.append(name)
                return True
        return False

    def resolve(self):
        """Finds versions of all that it needs; takes out what is not here and only for tests, or optional. Returns what is wrong, or None."""
        for _ in range(40):
            code, _, said = self.cargo("fetch", "--target", HOST, *[x for x in self.options if x != "--release"])
            if code == 0:
                return None
            names = [x for found in MISSING.findall(said) for x in found if x]
            names += [user for name in names for user in self.users_of(name)]
            if not self.drop_dependency(names):
                return " ".join(x.strip() for x in said.splitlines()[:4])[:200]
        return "too many dependencies are missing"

    def build(self):
        """{name of the target: program} of the tests, and {target or crate: its first error}."""
        _, out, said = self.cargo("build", "--keep-going", "--lib", "--bins", "--tests", "--message-format=json", "-j", CARGO_JOBS, *self.options)
        programs, errors, self.libraries = {}, {}, {}
        for line in out.splitlines():
            if not line.startswith("{"):
                continue
            message = json.loads(line)
            if "target" not in message:
                continue
            name = f"{message['target']['kind'][0]} {message['target']['name']}"
            if message["reason"] == "compiler-artifact" and not message["profile"]["test"]:
                key = message["package_id"], name, tuple(message["features"]), str(message["profile"])
                self.libraries[key] = [x for x in message["filenames"] if not x.endswith(".rmeta")]
            if message["reason"] == "compiler-artifact" and message.get("executable") and message["profile"]["test"]:
                programs[name] = message["executable"]
            elif message["reason"] == "compiler-message" and message["message"]["level"].startswith("error"):
                errors.setdefault(name, "\n".join(message["message"]["rendered"].splitlines()[:4]))
        if not programs and not errors:
            errors["cargo"] = said[-500:]
        # The compiler that dies has no message of its own.
        self.without = "\n".join(["for want of another crate", *errors.values(), *[x for x in said.splitlines() if x.startswith("error")]][:4])
        return programs, errors

    def documentation(self, derust=None, test=None):
        """As `tests`, for the examples in the documentation. This is the project of rustc, for rustdoc reads the crates that others compiled;
        with `derust`, the same project of derust, that compiles the examples and gives the libraries."""
        environment = {**self.environment, "TMPDIR": f"{self.directory}/tmp", "HOME": f"{self.directory}/tmp", "CARGO_HOME": CARGO_HOME,
                       "RUSTUP_HOME": RUSTUP_HOME, "RUST_BACKTRACE": "0"}
        # The sandbox does not show the programs of rustup in ~/.cargo/bin.
        environment["PATH"] = f"{toolchain()}/bin:{environment['PATH']}"
        readable = [CARGO_HOME]
        if derust:
            derust.build_for_documentation(self)
            with open(f"{self.directory}/pairs", "w") as f:
                json.dump(self.pairs(derust), f)
            environment.update(PAIRS=f"{self.directory}/pairs", DERUST=derust.compiler, RUSTC_BOOTSTRAP="1",
                               RUSTDOCFLAGS=f"-Zunstable-options --test-builder {self.builder}")
            readable += [os.path.dirname(derust.compiler), CACHE]
        os.makedirs(f"{self.directory}/tmp", exist_ok=True)
        # rustdoc takes these apart at each space, so a whole name like `src/a.rs - a::B (line 9)` finds nothing: all of `a::B` are run.
        chosen = [test.split(" - ")[-1].split(" (line")[0].split()[0]] if test else []
        command = sandboxed(["cargo", "test", "--doc", *self.options, "--", "--test-threads=4", *chosen], self.directory, readable)
        try:
            done = run_limited(command, BUILD_SECONDS, cwd=self.sources, env=environment)
        except subprocess.TimeoutExpired:
            return {}, "no end", ""
        found = {k: v for k, v in OUTCOME.findall(done.stdout) if v != "ignored" and " - compile fail" not in k}
        if done.stderr.startswith("bwrap:"):
            sys.exit(f"cratetests.py: cannot run rustdoc for {self.crate}: {done.stderr[-500:]}")
        return found, done.returncode, done.stdout[-3000:] + done.stderr[-3000:]

    def pairs(self, derust):
        """{path in this project: that in the one of derust}. Mostly cargo gives a file the same name in both; else it is that of the same crate."""
        same = lambda path: path.replace(f"{self.target}/", f"{derust.target}/")
        pairs = {old: new for key, files in self.libraries.items() for old, new in zip(files, derust.libraries.get(key, []))
                 if not os.path.exists(same(old))}
        pairs.update({os.path.dirname(old): os.path.dirname(new) for old, new in list(pairs.items())})
        return {**dict(sorted(pairs.items(), reverse=True)), f"{self.target}/": f"{derust.target}/"}

    def build_for_documentation(self, theirs):
        """The examples may need another build of the libraries, with other settings: does the project of rustc have one that is not here?
        rustdoc itself fails here, as it cannot read them."""
        names = lambda target: {os.path.relpath(x, target) for x in glob.glob(f"{target}/**/*.rlib", recursive=True)}
        if not self.documented and names(theirs.target) - names(self.target):
            self.cargo("test", "--doc", *self.options, "--", "--list")
        self.documented = True

    def run(self, program, *arguments, seconds=None):
        seconds = seconds or self.allowed.get(program, RUN_SECONDS)
        with open(f"{self.sources}/Cargo.toml", "rb") as f:
            package = tomllib.load(f)["package"]
        scratch = f"{self.directory}/tmp"
        os.makedirs(scratch, exist_ok=True)
        environment = {k: v for k, v in os.environ.items() if k in ("PATH", "LANG", "USER")}
        environment.update(HOME=scratch, TMPDIR=scratch, CARGO_MANIFEST_DIR=self.sources, CARGO_PKG_NAME=package["name"],
                           CARGO_PKG_VERSION=str(package.get("version", "")), RUST_BACKTRACE="0", CARGO="cargo")
        command, readable = [program, *arguments], []
        if self.wasm:
            command = [WASMTIME, "run", "-C", "cache=n", "--dir", scratch, "--dir", self.sources, "--env", f"CARGO_MANIFEST_DIR={self.sources}", *command]
            readable = [WASMTIME]
        command = sandboxed(command, self.directory, readable)
        try:
            done = run_limited(command, seconds, cwd=self.sources, env=environment, preexec_fn=lambda: limits(1 << 42 if self.wasm else MEMORY, max(CPU_SECONDS, 0 if MAC else 4 * seconds)))
        except subprocess.TimeoutExpired as late:
            return "no end", late.output or "", ""
        if done.returncode in (128 + signal.SIGXCPU, -signal.SIGXCPU):  # too much processor time is too long, no crash
            return "no end", done.stdout, done.stderr
        return done.returncode, done.stdout, done.stderr

    def tests(self, program):
        """{test: "ok" or what it is else}, and the output."""
        skips = self.skips.get(program, [])
        code, out, err = self.run(program, "--test-threads=4", *(["--exact"] if skips else []), *(x for test in skips for x in ("--skip", test)))
        found = dict(OUTCOME.findall(out))
        if not re.search(r"(?m)^running \d+ tests?$", out):
            found = {"(main)": "ok" if code == 0 else f"exit {code}"}
        return {k: v for k, v in found.items() if v != "ignored"}, code, out[-3000:] + err[-3000:]

    def one_test(self, program, test):
        """Runs one test by itself: did it pass, and what did it say?"""
        arguments = [] if test == "(main)" else [test, "--exact"]
        code, out, err = self.run(program, *arguments, seconds=max(ALONE_SECONDS, self.allowed.get(program, 0)))
        if test != "(main)" and re.search(r"(?m)^running 0 tests$", out):
            return False, NOT_THERE
        passed = code == 0 and (test == "(main)" or re.search(r"(?m)^test .*\.\.\. ok", out))
        return bool(passed), f"{how_it_ended(code)}\n{out[-1500:]}{err[-1500:]}"


NOT_THERE = "does not exist in this build: a `cfg` or the build script of the crate left it out"


def how_it_ended(code):
    if not isinstance(code, int) or code < 129:
        return "no end within its time" if code == "no end" else f"exit {code}"
    try:
        return f"killed by signal {code - 128} ({signal.Signals(code - 128).name})"
    except ValueError:
        return f"exit {code}"


# ---- one crate ----

WHOLE = "(the whole program)"
Result = collections.namedtuple("Result", "crate good all failures errors ends unsteady dropped", defaults=((), (), ()))


class Comparison:
    """The tests of a crate, compiled by both."""

    def __init__(self, theirs, ours):
        self.theirs, self.ours = theirs, ours
        self.programs, self.errors = theirs.build()
        self.wanted, self.seconds, self.too_long, self.skipped = {}, {}, [], {}  # `skipped`: {target: tests that rustc's own program dies of or hangs in}
        for target, program in self.programs.items():
            theirs.allowed[program] = MOST
            started = time.time()
            found, code, _ = theirs.tests(program)
            while code not in (0, 101):
                # What lies behind counts, too, without the tests that rustc's own program dies of or hangs in.
                more = self.culprits(theirs, program, code)
                if not more or len(theirs.skips.get(program, [])) > CRASHES:
                    break
                theirs.skips[program] = self.skipped[target] = theirs.skips.get(program, []) + more
                started = time.time()
                found, code, _ = theirs.tests(program)
            self.wanted[target], self.seconds[target] = passed(found), round(time.time() - started, 1)
            if code == "no end":  # no test of it counts, for ours could not be held to anything
                self.too_long.append(target)
                self.wanted[target] = []
        if theirs.examples_in_documentation and not theirs.wasm and any(target.split()[0] in ("lib", "rlib") for target in self.programs):
            self.wanted[DOC] = passed(theirs.documentation()[0])
        self.count = self.good = sum(map(len, self.wanted.values()))
        self.failures = []
        self.slow = []  # (target, seconds of rustc's test program, of ours)
        self.unsteady = []  # (target, test, how): it failed among the others and not by itself, or with rustc too. Not counted, but never kept quiet

    def run_ours(self):
        mine, self.errors = self.ours.build()
        for target, tests in self.wanted.items():
            if not tests:
                continue
            if target != DOC and target not in mine:
                self.good -= len(tests)
                self.failures.append((target, f"{len(tests)} tests", "does not compile\n" + self.errors.pop(target, self.ours.without)))
                continue
            if target != DOC:
                self.ours.skips[mine[target]] = self.skipped.get(target, [])
                self.ours.allowed[mine[target]] = max(RUN_SECONDS, round(TIMES * self.seconds.get(target, 0)))
            started = time.time()
            found, code, output = self.theirs.documentation(self.ours) if target == DOC else self.ours.tests(mine[target])
            seconds = round(time.time() - started, 1)
            if target in self.seconds and seconds > max(SLOW_SECONDS, SLOW * self.seconds[target]):
                self.slow.append((target, self.seconds[target], seconds))
            if target != DOC and isinstance(code, int) and code > 128:
                found = {**self.behind_crashes(self.ours, mine[target]), **found}
            bad = sorted((test for test in tests if found.get(test) != "ok"), key=lambda test: found.get(test) is None)
            for test in bad[:MANY]:
                self.look_again(target, mine.get(target), test, found.get(test))
            if len(bad) > MANY:
                self.good -= len(bad) - MANY
                self.failures.append((target, f"{len(bad) - MANY} more tests", ""))
            if code not in (0, 101):
                self.failures.append((target, WHOLE, f"{how_it_ended(code)}\n{output[-1500:]}"))

    def culprits(self, project, program, code):
        """The tests that a program was killed by, or hangs in."""
        if code != "no end":
            return [test for test, how in self.behind_crashes(project, program).items() if "had begun" in how]
        _, out, _ = project.run(program, "--test-threads=4", *(["--exact"] if project.skips.get(program) else []), *(x for test in project.skips.get(program, []) for x in ("--skip", test)), seconds=80)
        ended = dict(OUTCOME.findall(out))
        return [test for test in re.findall(r"(?m)^test (.+?) has been running for over 60 seconds", out) if test not in ended]

    def behind_crashes(self, project, program):
        """The tests of a program that is killed, in one thread: so the last that has begun is the one that did it. Without that one again, for what comes behind."""
        found, killers = {}, list(project.skips.get(program, []))
        for _ in range(CRASHES):
            code, out, _ = project.run(program, "--test-threads=1", *(["--exact"] if killers else []), *(x for test in killers for x in ("--skip", test)))
            found = {**dict(OUTCOME.findall(out)), **found}
            begun = re.findall(r"(?m)^test (.+?)(?: - should panic)? \.\.\.(?! ?(?:ok|FAILED|ignored|bench))", out)
            if not isinstance(code, int) or code < 129 or not begun or begun[-1] in killers:
                break
            killers.append(begun[-1])
            found[begun[-1]] = f"{how_it_ended(code)}, in one thread, when this test had begun"
        return {test: how for test, how in found.items() if how != "ignored"}

    def bad_ends(self):
        """The test programs of ours that were killed, crashed or had no end, however many tests had passed before; and those that end so with rustc, too."""
        ours, both = [], []
        for target in [target for target, test, _ in self.failures if test == WHOLE]:
            code = self.theirs.tests(self.programs[target])[1]
            (ours if code in (0, 101) else both).append(target)
        return ours, both

    def count_failures(self, target, program, test, how, said):
        """A test that has failed at least once with ours: how often does it, beside rustc's at the same time? One that fails now and then with ours alone may be a race or a register that is seldom wrong."""
        ours, theirs, runs, why = side_by_side((self.ours, program), (self.theirs, self.programs[target]), test)
        self.good -= 1
        counts = f"by itself it fails {ours} of {runs} times, with rustc {theirs} of {runs}"
        if differs(ours, theirs, runs):
            self.failures.append((target, test, f"{counts}\n{why or said}"))
        else:
            self.count -= 1
            self.unsteady.append((target, test, f"{ONLY_OURS if ours and not theirs else ''}{how or 'it did not run'}; {counts}"))

    def look_again(self, target, program, test, how):
        """A test has failed, or did not run. Is that so if it runs by itself, and only with derust?"""
        if target == DOC:
            found, _, said = self.theirs.documentation(self.ours, test)
            good = found.get(test) == "ok"
        else:
            good, said = self.ours.one_test(program, test)
        if good and how is None:
            return  # another one ended the program
        if target != DOC:
            return self.count_failures(target, program, test, how, said)
        self.good -= 1
        if good:
            self.count -= 1
            self.unsteady.append((target, test, f"{how}; by itself ok"))
        else:
            self.failures.append((target, test, said))


def differs(ours, theirs, runs):
    return ours - theirs >= MORE or ours == runs and not theirs


def side_by_side(ours, theirs, test):
    """(failures of the first, of the second, runs of each, what the first one said when it failed). Each is (project, program); both run at the same time, so they meet the same load."""
    failed, runs, why, until = [0, 0], 0, "", time.time() + COUNT_SECONDS

    def one(_):
        with concurrent.futures.ThreadPoolExecutor(2) as pair:
            return list(pair.map(lambda side: side[0].one_test(side[1], test), (ours, theirs)))

    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        # First 20 of each; 40 more where ours fails more often, but not clearly.
        for more in (20, 40):
            for _ in range(0, more, 4):
                if time.time() > until and runs:
                    return *failed, runs, why
                for (good, said), (other, _) in pool.map(one, range(4)):
                    runs += 1
                    failed[0] += not good
                    failed[1] += not other
                    why = why or ("" if good else said)
                if failed[0] == runs and not failed[1]:  # four times out of four: it is no matter of chance
                    return *failed, runs, why
            if failed[0] <= failed[1] or differs(*failed, runs):
                break
    return *failed, runs, why


def passed(found):
    return [test for test, how in found.items() if how == "ok"]


def compare(crate, args, directory):
    """Runs the tests of `crate` with both. `good`: tests that pass with both; `all`: those that pass with rustc."""
    if not unpack(crate, f"{directory}/source"):
        return Result(crate, 0, 0, [], {"cargo": "not in the registry"})
    theirs, ours = Project(crate, directory, "rustc", args), Project(crate, directory, args.compiler, args)
    # derust is for x86-64-v3 with two features more if nobody says otherwise. A crate that asks which instructions are certain is another one with others, and may have
    # other tests. Both are told, as cargo names files by the flags, and the examples in the documentation go by the names.
    if HOST.startswith("x86_64") and not theirs.wasm and "target-cpu" not in theirs.environment["RUSTFLAGS"]:
        for project in (theirs, ours):
            project.environment["RUSTFLAGS"] += " -C target-cpu=x86-64-v3 -C target-feature=+aes,+pclmulqdq"
    problem = theirs.resolve()
    if problem:
        return Result(crate, 0, 0, [], {"cargo": problem})
    both = Comparison(theirs, ours)
    ends = []
    if args.compiler != "rustc" and both.count:
        both.run_ours()
        ends = both.bad_ends()[0]
    return Result(crate, both.good, both.count, both.failures, both.errors, ends, both.unsteady, theirs.dropped)


# ---- the list ----

def read_list():
    """{(name, version): [with rustc, with derust, the same with -O, `quick` or nothing, a note or nothing]}"""
    if not os.path.exists(LIST):
        return {}
    with open(LIST) as f:
        lines = [line.partition(" # ") for line in f if line.strip() and line[0] != "#"]
    known = {}
    for line, _, why in lines:
        x = line.split()
        known[x[0], x[1]] = [*map(int, x[2:6]), *x[6:], *(["# " + why.strip()] if why else [])]
    return known


def write_list(known):
    with open(LIST, "w") as f:
        f.write(HEAD)
        for (name, version), values in sorted(known.items()):
            f.write(" ".join(map(str, (name, version, *values))) + "\n")


def all_crates():
    found = set()
    for name in ("realcrates.txt", "realtrees.txt"):
        with open(os.path.join(ROOT, "tests", name)) as f:
            found |= {tuple(line.split()[:2]) for line in f if line.strip() and line[0] != "#"}
    return sorted(found)


def run_crates(crates, args, base):
    def one(crate):
        directory = os.path.join(base, crate)
        try:
            return compare(crate, args, directory)
        finally:
            if not args.keep:
                shutil.rmtree(directory, ignore_errors=True)

    with concurrent.futures.ThreadPoolExecutor(args.j) as pool:
        for result in pool.map(one, crates):
            show(result, args.verbose)
            yield result


def show(result, verbose):
    if result.good < result.all or result.ends or result.unsteady or verbose:
        print(f"{result.crate}: {result.good} of {result.all}", flush=True)
    for target in result.ends:
        print(f"  FAILS: {target}: the test program crashes or has no end, and rustc's does not")
    for target, test, how in result.unsteady:
        print(f"  NOW AND THEN: {target}: {test}: {how}")
    if result.dropped and verbose:
        print(f"  without {', '.join(result.dropped)}: these are not here, and only tests or optional parts need them")
    if result.good < result.all:
        for target, test, said in result.failures:
            print(f"  {'NOT THERE' if said == NOT_THERE else 'FAILS'}: {target}: {test}")
            if said == NOT_THERE:
                print(f"      {said}")
            elif verbose:
                print("\n".join("      " + x[:200] for x in said.splitlines()[-14:]))
    if verbose and not result.all:
        for target, error in list(result.errors.items())[:4]:
            print(f"  {target}: " + error.replace("\n", "\n      "))


def parse():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("compiler")
    parser.add_argument("crates", nargs="*")
    parser.add_argument("-O", action="store_true")
    parser.add_argument("--target")
    parser.add_argument("--lints")
    parser.add_argument("-j", type=int, default=4)
    parser.add_argument("-v", dest="verbose", action="store_true")
    parser.add_argument("--quick", action="store_true")
    parser.add_argument("--sample", action="store_true")
    parser.add_argument("--update", action="store_true")
    parser.add_argument("--list", action="store_true")
    parser.add_argument("--keep")
    args = parser.parse_args()
    if args.compiler != "rustc":
        args.compiler = os.path.abspath(args.compiler)
    return args


def chosen(args, known):
    """The crates to run, as (name, version)."""
    crates = all_crates() if args.list else sorted(known)
    if args.quick:
        crates = [x for x in crates if "quick" in known[x]]
    if args.sample:
        crates = [x for x in crates if scores.in_sample(x[0])]
    if args.crates:
        crates = [x for x in (all_crates() + crates) if x[0] in args.crates or "-".join(x) in args.crates]
    return list(dict.fromkeys(crates))


def main():
    args = parse()
    known = read_list()
    crates = chosen(args, known)
    base = args.keep or tempfile.mkdtemp(prefix="cratetests")
    column = 2 if args.O else 0
    worse = []
    good = every = unsteady = dropped = empty = 0
    counted = 0
    try:
        for (name, version), result in zip(crates, run_crates(["-".join(x) for x in crates], args, base)):
            values = [0, 0, 0, 0] if args.target or args.lints is not None else known.get((name, version), [0, 0, 0, 0])
            good, every = good + result.good, every + result.all
            counted += min(result.good, values[0]) if scores.in_sample(name) else 0
            worse += [f"{name}: {target}: its test program crashes or has no end" for target in result.ends]
            unsteady += len(result.unsteady)
            dropped += bool(result.dropped)
            empty += not result.all
            if result.all and result.good < min(values[column + 1], result.all):
                worse.append(f"{name}: {result.good} of {result.all}, it was {values[column + 1]}")
            # The list was made on Linux. Fewer tests with rustc mean that some are no longer built, or that nothing was compared.
            if sys.platform == "linux" and not (args.update or args.list) and result.all + len(result.unsteady) < values[column]:
                worse.append(f"{name}: only {result.all} tests pass with rustc, there were {values[column]}: {'; '.join(f'{k}: {v[-200:]}' for k, v in list(result.errors.items())[:2])}")
            if result.all and not args.target and args.lints is None and (args.update or args.list):
                values[column:column + 2] = result.all, result.good
                known[name, version] = values
                write_list(known)
    finally:
        if not args.keep:
            shutil.rmtree(base, ignore_errors=True)
    if not (args.O or args.target or args.lints is not None or args.quick or args.crates or args.list) and sys.platform == "linux":
        # As many as the list says that pass with rustc: a crate that is not here, or cannot be built, has none that is right.
        scores.tell(args.compiler, "crate-tests", counted, sum(x[0] for (name, _), x in known.items() if scores.in_sample(name)))
    for line in worse:
        print("WORSE:", line)
    print(f"tests of real crates: {good} of {every} pass, from {len(crates)} crates; {unsteady} tests failed only now and then; {empty} crates have no test that counts, {dropped} were tested without a dependency that is not here")
    return bool(worse)


if __name__ == "__main__":
    sys.exit(main())

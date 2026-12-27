#!/usr/bin/env python3
"""Does derust build well-known programs and libraries of crates.io in their present versions, and do they then work?

    tools/apps.py add NAME..             puts the newest versions of these into tests/apps.txt, or in the place of older ones
    tools/apps.py run COMPILER [NAME..]  builds all of the list, or these; goes on where it was stopped
        -O            with --release
        -j N          programs at the same time (3)
        --again       also those that have a result with this compiler
        --fresh       all of them, and rustc's side too, with the newest versions of what they need
        --keep        leaves all folders of what is built
        --unchecked   with -C borrowck=no, results in files of their own: what the borrow checker rejects may be wrong code too
                      ends with an error if one of them could not be compared, for example because the disk is full
        --engine COMPILER  after that builds each program once more, with one process of COMPILER for all its crates (tools/oneprocess.py),
                      and runs the tests and commands with ITS programs; not with -O. The result has a line of its own: right, wrong, now and then, or not tried
    tools/apps.py show [COMPILER] [-O] [--unchecked] [-v]  the table of the last results, the failures by their cause, and where the
                      time went; results that are not from COMPILER are named as such and counted apart
    tools/apps.py table [-O]             writes them into tests/apps-results.tsv: causes, with who has them, and programs
    tools/apps.py why COMPILER NAME [-O]  builds one app with COMPILER in work/why-NAME, which stays, and prints all that it says
    tools/apps.py again COMPILER NAME [CRATE..]  after `why`: only the crates that failed, each by itself
    tools/apps.py some ..                what `run` starts, through `busy` where there is that: programs one after the other, for some minutes
    tools/apps.py one ..                 one program: what `some` starts

For the machine for tests. Each is built with all its programs, examples and tests, once with rustc and once with COMPILER. What
rustc builds, COMPILER must; a test that passes with rustc must pass; and the commands of the list must print the same. What
fails is built again with -C borrowck=no, which says whether the borrow checker rejects it.

What rustc gave is kept, with the Cargo.lock that it had, and next time only COMPILER builds. That is enough to say that a
program is fine. Where something fails, rustc's side is built after all: nothing counts as a failure on the word of an old run.

A line of tests/apps.txt: name, version, maybe `features=a,b` or `no-default`, and after each ` $ ` a command for bash, run
where the sources are, that finds the programs of the crate.

Only `cargo fetch` uses the network, and it runs nothing of what it fetches. Build scripts, macros, tests and programs run
without network, see nothing of the home directory and can write only in the folder of their program.
Everything lies in $APPS (target/apps): `cargo` what is fetched, `std` images
of the library, `work` folders in use, `results` a file for each program, `rustc` what is kept of rustc's side.
"""
import argparse
import collections
import concurrent.futures
import contextlib
import ctypes
import fcntl
import hashlib
import json
import os
import re
import resource
import shutil
import signal
import subprocess
import sys
import threading
import time
import tomllib
import traceback

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
APPS = os.path.abspath(os.environ.get("APPS", f"{ROOT}/target/apps"))
os.environ.update(CARGO_HOME=f"{APPS}/cargo", DERUST_CACHE=f"{APPS}/std")
import cratetests  # reads both
import oneprocess

LIST = os.environ.get("APPS_LIST", f"{ROOT}/tests/apps.txt")  # another one: a set that whoever works on the compiler has not seen
TABLE = f"{ROOT}/tests/apps-results.tsv"
HEAD = "# Programs and libraries that tools/apps.py builds: see there.\n"
BUSY = os.path.expanduser("~/src/derust/busy")
SEPARATOR = " $ "
UNCHECKED = "-C borrowck=no"
# Our default processor since 27 December 2026, x86-64-v3+, in the words of rustc. Its own default is the oldest one: then `cfg(target_feature)` and build scripts choose other code, and two different programs
# are compared (httparse had two tests less, smol needed another crate).
SAME_PROCESSOR = "-C target-cpu=x86-64-v3 -C target-feature=+aes,+pclmulqdq" if cratetests.HOST.startswith("x86_64") else ""
FREE = 30 << 30  # so many bytes stay free on the disk: with less a run waits
BUILD_SECONDS = 1800
OUR_SECONDS = 300  # a build of ours: the longest takes a minute, and one that hangs must not hold up the machine
ONE_SECONDS = 3600
FILLER = os.environ.get("FILLER")  # a file. With it a run only fills an idle machine: one program for each job, and none begins while a benchmark waits there or while the file exists
SHARE_SECONDS = 1 if FILLER else 240  # so long a job of the queue begins further programs: with one for each they waited ten times as long as they took
# A crate may take our compiler so many times the processor time of the last run, or of rustc if there was none, but always these seconds.
TIMES, LEAST = 3, 10
JOBS = "8"
TRIES = int(os.environ.get("TRIES", 3))  # builds by the engine: it has many threads, and what depends on which is first shows only sometimes
CALL = '"$DERUST" $DERUST_FLAGS "$@"'
WRAPPER = cratetests.WRAPPER.replace('"$DERUST" "$@"', CALL)
LOOK = 2  # seconds between two looks of `Watch`
ROOM = 500  # seconds of processor time until the kernel stops a compiler; before that `Watch` does so, once it has seen what the threads do
# Writes down the processor time of each call, by package and crate. A compiler that a signal ended must look so to cargo.
TIMED = WRAPPER.replace(f"exec {CALL}", f"""crate="$CARGO_PKG_NAME $CARGO_PKG_VERSION $CARGO_CRATE_NAME"
case " $* " in *" --test "*) crate="$crate (tests)";; esac
TIMEFORMAT="%U $crate"
while IFS=$'\t' read -r seconds name; do
    [ "$name" != "$crate" ] || ulimit -S -t $((seconds + {ROOM}))
done < "$DERUST_TIMES.limits"
{{ time {CALL} 2>&3; }} 3>&2 2>> "$DERUST_TIMES"
code=$?
[ $code -le 128 ] || kill -$((code - 128)) $$
{oneprocess.NOTES}exit $code""").replace("#!/bin/bash\n", "#!/bin/bash\nunset DERUST_WORLD  # a build script of the engine calls this too\n", 1)
# For `why`: what failed can be called again, by `again`.
KEEPER = WRAPPER.replace(f"exec {CALL}", CALL + ''' && exit
code=$?
again="$(dirname "$0")/failed/$2-$$.sh"
{
    printf 'cd %q || exit 1\\n' "$PWD"
    export -p | grep -E '^declare -x (CARGO|OUT_DIR)'
    # with the flags of this run, and with room for more: `bash CALL -j1`
    printf '"$DERUST" '
    printf '%q ' $DERUST_FLAGS "$@"
    printf '"$@"\\n'
} > "$again"
exit $code''')

KEPT = 3  # another number if what is kept, or how rustc is called, changes: then nothing old counts
LIBC = ctypes.CDLL(None)
ASKED = "APPS_ASKED"  # when `run` asked `busy` for a job
REPORT = "== done: "  # begins the lines that `some` writes for `run`

App = collections.namedtuple("App", "name version features commands")


# ---- the list ----


def read_app(line):
    first, *commands = line.strip().split(SEPARATOR)
    name, version, *features = first.split()
    return App(name, version, features, commands)


def line_of(app):
    return SEPARATOR.join([" ".join([app.name, app.version, *app.features]), *app.commands])


def read_list():
    if not os.path.exists(LIST):
        return []
    with open(LIST) as f:
        return [read_app(line) for line in f if line.strip() and not line.startswith("#")]


def write_list(apps):
    with open(LIST, "w") as f:
        f.write(HEAD)
        for app in sorted(apps):
            f.write(line_of(app) + "\n")


def fetch(name, version):
    """Lets cargo get the sources of a crate and of what it needs; returns the version, or None and what cargo said."""
    directory = f"{APPS}/work/fetch-{name}"
    os.makedirs(f"{directory}/src", exist_ok=True)
    with open(f"{directory}/Cargo.toml", "w") as f:
        f.write(f'[package]\nname = "fetches"\nversion = "0.0.0"\nedition = "2021"\n[dependencies.wanted]\npackage = "{name}"\nversion = "{version}"\n[workspace]\n')
    with open(f"{directory}/src/lib.rs", "w"):
        pass
    done = subprocess.run(["cargo", "fetch", "--target", cratetests.HOST], cwd=directory, capture_output=True, text=True)
    found = None
    if done.returncode == 0:
        with open(f"{directory}/Cargo.lock") as f:
            found = re.search(rf'name = "{re.escape(name)}"\nversion = "([^"]+)"', f.read())
    shutil.rmtree(directory)
    return (found[1], "") if found else (None, done.stderr[-400:])


def add(names):
    apps = {app.name: app for app in read_list()}
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for name, (version, said) in zip(names, pool.map(lambda name: fetch(name, "*"), names)):
            if not version:
                print(f"{name}: {said}")
                continue
            apps[name] = apps.get(name, App(name, "", [], []))._replace(version=version)
    write_list(apps.values())


# ---- one program ----


def stacks_of(pid, program):
    """`program`: its file, as gdb does not find it in the sandbox by itself. What each thread of a process does, twice, 5 s apart: one that waits stays where it is, one that goes round in a circle is elsewhere in it."""
    said = ""
    for again in (False, True):
        if again:
            time.sleep(5)
        try:
            seen = subprocess.run(["gdb", "-nx", "-batch", "-ex", "set pagination off", "-iex", "set sysroot /", "-ex", "thread apply all bt 45", "-p", str(pid), *([program] if os.path.isfile(program) else [])],
                                  capture_output=True, text=True, errors="replace", stdin=subprocess.DEVNULL, timeout=120)
            text = "\n".join(line[:300] for line in seen.stdout.splitlines() if line.startswith(("Thread ", "#")))
            said += f"-- {time.strftime('%H:%M:%S')}\n{text or seen.stderr[-600:]}\n"
        except (OSError, subprocess.TimeoutExpired) as error:
            said += f"-- no stacks: {error}\n"
    return said


def note_hang(name, pid, why):
    """Writes the stacks of a compiler that is about to be stopped into a file of its own, and returns its path."""
    os.makedirs(f"{APPS}/hangs", exist_ok=True)
    path = f"{APPS}/hangs/{name}-{time.strftime('%m%d-%H%M%S')}-{pid}.txt"
    threads = subprocess.run(["ps", "-L", "-p", str(pid), "-o", "lwp,stat,etime,time,wchan:28"], capture_output=True, text=True).stdout
    command = subprocess.run(["ps", "-ww", "-p", str(pid), "-o", "args="], capture_output=True, text=True, errors="replace").stdout
    with open(path, "w") as f:
        f.write(f"{why}; load {os.getloadavg()[0]:.0f}\n{command}\n{threads}\n{stacks_of(pid, command.split(" ")[0].strip())}")
    print(f"HANGS? {name}: {why}, stacks in {path}", flush=True)
    return path


class Watch(threading.Thread):
    """Stops each compiler of a session that is over its limit of processor time, after `note_hang`. The wrapper has given it as its own limit, with ROOM more."""

    def __init__(self, name, session):
        super().__init__(daemon=True)
        self.app, self.session, self.over, self.paths = name, session, threading.Event(), []

    def run(self):
        while not self.over.wait(LOOK):
            seen = subprocess.run(["ps", "-s", str(self.session), "-o", "pid=,times="], capture_output=True, text=True).stdout
            for pid, seconds in (map(int, line.split()) for line in seen.splitlines()):
                try:
                    limit = resource.prlimit(pid, resource.RLIMIT_CPU)[0] - ROOM
                    if 0 < limit < seconds:
                        path = note_hang(self.app, pid, f"{seconds} s of processor time, {limit} allowed")
                        with open(f"/proc/{pid}/stat") as f:
                            if f.read().rpartition(")")[2].split()[0] in "ZX":
                                continue  # it has ended by itself, just in time
                        os.kill(pid, signal.SIGXCPU)
                        self.paths.append(path)
                except (ProcessLookupError, PermissionError, FileNotFoundError):
                    pass  # it has ended


def busiest(session):
    """The process of a session with most processor time, without the ones that only wait for others."""
    seen = subprocess.run(["ps", "-s", str(session), "-o", "pid=,times=,comm="], capture_output=True, text=True).stdout
    found = [line.split(None, 2) for line in seen.splitlines()]
    found = [(int(seconds), int(pid)) for pid, seconds, name in found if name.strip() not in ("cargo", "bwrap", "bash", "wrapper")]
    return max(found)[1] if found else None


def note_what_runs(session, path):
    """Adds to `path` what all threads of a session do. One compile never ended (tantivy, 2026-12-27) and could not be made to do it again:
    a thread without processor time waits for another one, one with much of it goes round in a circle."""
    columns = "pid,lwp,ppid,stat,etime,time,wchan:28,args"
    seen = subprocess.run(["ps", "-L", "-s", str(session), "-o", columns], capture_output=True, text=True, errors="replace")
    with open(path, "a") as f:
        f.write(f"== {time.strftime('%Y-%m-%d %H:%M')}\n" + "".join(line[:400] + "\n" for line in seen.stdout.splitlines()))


class Built(cratetests.Project):
    """An app, built in the sandbox with one of the compilers."""

    examples_in_documentation = False  # tools/cratetests.py has these

    def __init__(self, app, directory, compiler, args):
        args = argparse.Namespace(O=args.O, target=None, lints=None)
        super().__init__(f"{app.name}-{app.version}", directory, compiler, args)
        with open(f"{directory}/wrapper", "w") as f:
            f.write(TIMED)
        self.environment["RUSTC"] = f"{directory}/wrapper"
        self.asked = [f"--features={x[9:]}" if x.startswith("features=") else "--no-default-features" for x in app.features]
        self.flags = ""
        self.built, self.errors, self.crashes = set(), {}, []
        self.hangs = []  # files with the stacks of the compilers that were stopped
        self.finished = False  # does cargo say that all it was asked for is built?
        self.again = []  # the crates that were stopped, and had a second chance
        self.done = {}  # what `build` gave, by the flags
        self.time = collections.Counter()  # seconds, by what they were for
        self.crates = {}  # processor time of the compiler for each crate, of the first build
        self.calls = None  # a folder for notes of the calls of the compiler, see tools/oneprocess.py
        if compiler == "rustc":
            self.flags = SAME_PROCESSOR
        self.noted = self.flags  # the flags of the build whose calls are noted
        self.limits = {}  # {crate: seconds of processor time that its compilation may take}

    @contextlib.contextmanager
    def timed(self, what, name=""):
        """Also tells what is at work, for who looks at the job on the page of the queue."""
        side = "engine" if isinstance(self, Engine) else "rustc" if self.compiler == "rustc" else "derust"
        print(f"{time.strftime('%H:%M:%S')} {side}: {what} {name}", flush=True)
        started = cratetests.clock()
        try:
            yield
        finally:
            self.time[what] += cratetests.clock() - started

    def outside(self):
        """The environment of cargo in the sandbox."""
        scratch = f"{self.directory}/tmp"
        os.makedirs(scratch, exist_ok=True)
        # With -O our compiler checks its intermediate code: a rule that is broken there is wrong code.
        checked = {"VERIFY": "1"} if "--release" in self.options and self.compiler != "rustc" else {}
        return {**self.environment, **checked, "DERUST_FLAGS": self.flags, "DERUST_TIMES": f"{self.target}.times", "CARGO_HOME": cratetests.CARGO_HOME, "RUSTUP_HOME": cratetests.RUSTUP_HOME,
                "HOME": scratch, "TMPDIR": scratch, "PATH": f"{cratetests.toolchain()}/bin:{self.environment['PATH']}"}

    def sandboxed(self, command):
        readable = [cratetests.CARGO_HOME, cratetests.CACHE, *([os.path.dirname(self.compiler)] if self.compiler != "rustc" else [])]
        return cratetests.sandboxed(command, self.directory, readable)

    def cargo(self, *arguments):
        """Its exit code, output and messages. `fetch` has the network, and all else the sandbox."""
        environment = self.outside()
        if self.calls and self.flags == self.noted:
            os.makedirs(self.calls, exist_ok=True)
            environment["DERUST_CALLS"] = self.calls
        with open(f"{self.target}.times.limits", "w") as f:
            f.writelines(f"{seconds}\t{crate}\n" for crate, seconds in self.limits.items())
        limit = BUILD_SECONDS if self.compiler == "rustc" or arguments[0] == "fetch" else OUR_SECONDS
        command = ["cargo", *arguments]
        if arguments[0] == "fetch":
            environment.update({name: os.environ[name] for name in ("HOME", "PATH")}, CARGO_NET_OFFLINE="false")
            environment.pop("TMPDIR")
        else:
            command = self.sandboxed(command)
        return self.ends(command, environment, limit)

    def ends(self, command, environment, limit):
        """Runs it for `limit` seconds at most: its exit code, output and messages."""
        cargo = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, errors="replace",
                                 cwd=self.sources, env=environment, stdin=subprocess.DEVNULL, start_new_session=True)
        watch = Watch(self.crate, cargo.pid)
        watch.start()
        try:
            out, said = cratetests.communicate(cargo, limit)
        except subprocess.TimeoutExpired:
            note_what_runs(cargo.pid, f"{APPS}/hangs.txt")
            pid = busiest(cargo.pid)
            if pid and self.compiler != "rustc":
                self.hangs.append(note_hang(self.crate, pid, f"the build took more than {limit} s"))
            os.killpg(cargo.pid, signal.SIGKILL)
            out, _ = cargo.communicate()
            return 1, out, f"error: more than {limit} s"
        finally:
            watch.over.set()
            watch.join()
            self.hangs += watch.paths
        return cargo.returncode, out, said

    def build(self):
        """{target: program} of the tests, and {target: its first error}; `built` has all targets that are there. Done once."""
        if self.flags not in self.done:
            self.done[self.flags] = self.build_now()
        programs, errors = self.done[self.flags]
        return dict(programs), dict(errors)

    def build_now(self):
        with self.timed("build without borrowck" if self.flags != self.noted else "build"):
            command = ["build", "--keep-going", *self.library(), "--bins", "--examples", "--tests", "--message-format=json", *self.options, *self.asked]
            code, out, said = self.cargo(*command, "-j", JOBS)
            # With many more threads than cores a compilation takes three times its usual processor time (boa_engine, 28 December 2026).
            # So what was stopped has a second chance, one at a time; `again` tells that it needed one.
            if self.hangs and "signal: 24" in said:
                self.again = re.findall(r"could not compile (`[^`]+`[^\n]*)\n\nCaused by:\n[^\n]*\(signal: 24", said)
                code, out, said = self.cargo(*command, "-j", "1")
        self.finished = code == 0
        self.crates = self.crates or self.read_times()
        programs, self.built, self.errors, self.libraries = {}, set(), {}, {}
        for message in map(json.loads, (line for line in out.splitlines() if line.startswith("{"))):
            if "target" not in message:
                continue
            name = f"{message['target']['kind'][0]} {message['target']['name']}"
            if message["reason"] == "compiler-artifact":
                tests = message["profile"]["test"]
                self.built.add(f"{name} (tests)" if tests else name)
                if tests and message.get("executable"):
                    programs[name] = message["executable"]
            elif message["reason"] == "compiler-message" and message["message"]["level"].startswith("error"):
                self.errors.setdefault(name, "\n".join(message["message"]["rendered"].splitlines()[:8]))
        self.said = said
        # Each crash of our compiler, also one that it had while it looked for other errors.
        everything = said + "\n".join(json.loads(line)["message"].get("rendered") or "" for line in out.splitlines() if line.startswith('{"reason":"compiler-message"'))
        self.crashes += [line[:400] for line in dict.fromkeys(re.findall(r"^error: (?:internal compiler error|the compiler crashed|the compiler could not decide)[^\n]*", everything, re.M))]
        # A compiler that dies has no message of its own.
        # 70: a panic that it catches, see DERUST_STRICT.
        for crash in re.findall(r"error: could not compile (`[^`]+`[^\n]*)\n\nCaused by:\n[^\n]*\((signal[^)]*|exit status: 70)\)", said):
            stopped = "signal: 24" in crash[1]  # SIGXCPU, by `limits`
            self.errors.setdefault(crash[0], "error: stopped, it took too long" if stopped else f"error: the compiler dies: {crash[1]}")
        # What stops before there is a message for cargo, as with options that are not supported.
        for line in re.findall(r"^error(?:\[E\d+\])?: (?!could not compile|build failed|aborting due).*", said, re.M):
            self.errors.setdefault("compiler", line[:300])
        self.without = "\n".join(["for want of another crate", *self.errors.values()][:2])
        return programs, self.errors

    def tests(self, program):
        with self.timed("tests", os.path.basename(program)):
            return super().tests(program)

    def one_test(self, program, test):
        with self.timed("tests", f"{os.path.basename(program)} {test} by itself"):
            return super().one_test(program, test)

    def read_times(self):
        """{crate: processor time of its compilation}; one that is built twice, for programs and for build scripts, has the sum."""
        times = collections.Counter()
        with contextlib.suppress(FileNotFoundError), open(f"{self.target}.times") as f:
            for line in f:
                seconds, _, crate = line.strip().partition(" ")
                if crate and re.fullmatch(r"[\d.]+", seconds):
                    times[crate] += float(seconds)
        return dict(times)

    def library(self):
        """cargo does not take `--lib` for a crate that is only a program. A manifest of the registry names all targets."""
        with open(f"{self.sources}/Cargo.toml", "rb") as f:
            return ["--lib"] if "lib" in tomllib.load(f) or os.path.exists(f"{self.sources}/src/lib.rs") else []

    def runs(self, command):
        """The exit code and output of a command of the list."""
        scratch = f"{self.directory}/tmp"
        folder = f"{self.target}/{'release' if '--release' in self.options else 'debug'}"
        environment = {"PATH": f"{folder}:{folder}/examples:/usr/bin:/bin", "HOME": scratch, "TMPDIR": scratch, "LANG": "C.UTF-8", "TERM": "dumb"}
        try:
            with self.timed("commands", command):
                done = cratetests.run_limited(cratetests.sandboxed(["bash", "-c", command], self.directory), cratetests.RUN_SECONDS, cwd=self.sources, env=environment, preexec_fn=cratetests.limits)
        except subprocess.TimeoutExpired:
            return "no end", "", ""
        return done.returncode, done.stdout, done.stderr[-1500:]


def first_error(project):
    lines = [x for x in project.said.splitlines() if x.startswith("error")]
    return (list(project.errors.values()) or ["\n".join(lines[:3])])[0]


def compare_runs(app, theirs, ours, idle):
    """What the commands of the list say differently. A command that is not the same twice with rustc says nothing: it goes into `idle`."""
    different = []
    for command in app.commands:
        wanted = theirs.runs(command)
        found = ours.runs(command)
        if found[:2] != wanted[:2] and theirs.runs(command)[:2] != wanted[:2]:
            idle.append(command)
        elif found[:2] != wanted[:2]:
            different.append({"command": command, "rustc": [str(x)[:1500] for x in wanted], "derust": [str(x)[:1500] for x in found]})
    return different


# ---- what rustc gave ----


class Doubt(Exception):
    """Something of ours is not as rustc's side was when that was kept."""


class AgainstKept(cratetests.Comparison):
    """Our side of an app against what is kept of rustc's."""

    def __init__(self, theirs, ours, kept):
        self.theirs, self.ours, self.wanted, self.seconds, self.too_long = theirs, ours, kept["wanted"], kept["seconds"], kept["too long"]
        self.skipped = kept["skipped"]
        self.programs, self.errors, self.failures, self.unsteady, self.slow = {}, {}, [], [], []
        self.count = self.good = sum(map(len, self.wanted.values()))

    def look_again(self, target, program, test, how):
        self.failures.append((target, test, how or "it did not run"))  # all of them, for `compare_both`


def kept_file(app, args):
    return f"{APPS}/rustc/{app.name}-{app.version}{'-O' if args.O else ''}.json"


def kept_for(app, args):
    """What a kept file must be for. `rustc -vV` names the version and the machine."""
    version = subprocess.run(["rustc", "-vV"], capture_output=True, text=True, check=True).stdout
    return {"line": line_of(app), "rustc": version, "release": args.O, "format": KEPT}


def read_kept(app, args):
    """What rustc gave for this very line, or None. What has no `processor` was compiled for the oldest one: it counts as long as ours agrees with it. If not, rustc's side is built anew, as for any other difference."""
    if args.fresh or not os.path.exists(kept_file(app, args)):
        return None
    with open(kept_file(app, args)) as f:
        kept = json.load(f)
    return kept if kept["for"] == kept_for(app, args) else None


def read_manifests(project):
    """The manifest, from which `resolve` may take something, and the versions of all that the app needs."""
    texts = {}
    for name in ("Cargo.toml", "Cargo.lock"):
        with open(f"{project.sources}/{name}") as f:
            texts[name] = f.read()
    return texts


def keep(app, args, theirs, both):
    """Writes down what rustc gave. Each command runs twice: what is not the same then is kept as null."""
    commands = {}
    for command in app.commands:
        first, second = theirs.runs(command)[:2], theirs.runs(command)[:2]
        commands[command] = first if first == second else None
    write_json(kept_file(app, args), {
        "for": kept_for(app, args), "processor": SAME_PROCESSOR, "at": time.strftime("%Y-%m-%d %H:%M"), "manifests": read_manifests(theirs), "built": sorted(theirs.built),
        "errors": theirs.errors, "wanted": both.wanted, "seconds": both.seconds, "too long": both.too_long, "skipped": both.skipped, "commands": commands, "time": theirs.time, "crates": theirs.crates})


def is_slow(theirs, ours):
    """Do we take longer than half of rustc's time? A second or less may be the work of the machine."""
    return ours > 1 and ours > theirs / 2


def compare_with_kept(app, theirs, ours, kept):
    """The result if all is fine. If anything is not, or the versions are others now, `Doubt`."""
    if read_manifests(theirs) != kept["manifests"]:
        raise Doubt
    ours.build()
    both = AgainstKept(theirs, ours, kept)
    if set(kept["built"]) - ours.built and not ours.finished:
        raise Doubt
    both.run_ours()
    if both.failures:
        raise Doubt([[target, test, said[-300:]] for target, test, said in both.failures])
    if any(wanted and list(ours.runs(command)[:2]) != wanted for command, wanted in kept["commands"].items()):
        raise Doubt
    return {"verdict": "ok", "targets": len(kept["built"]), "missing": [], "errors": {}, "tests": both.count, "good": both.good, "failures": [], "runs": [], "slow tests": both.slow, "skipped": both.skipped, "dropped": theirs.dropped, "too long": both.too_long,
            "not compared": [command for command, wanted in kept["commands"].items() if not wanted]}


def write_json(path, value):
    with open(f"{path}.new", "w") as f:
        json.dump(value, f, indent=1)
    os.replace(f"{path}.new", path)


def own_errors(theirs, ours):
    """The errors of our build but for targets that rustc rejects, too."""
    return {target: error for target, error in ours.errors.items() if target not in theirs.errors}


def limit_of(seconds):
    return min(OUR_SECONDS, max(LEAST, round(TIMES * seconds)))


def time_to_keep(seconds, known, failed):
    """What counts for the next run: not the time of a compilation that was stopped, nor the short one of a crate with an error."""
    if known is None:
        return seconds
    if seconds >= limit_of(known) - 1:
        return known
    return max(seconds, known) if failed else seconds


class Engine(Built):
    """The same app, built from the plan of `ours` in one process."""

    def __init__(self, app, args, ours):
        use_images_of(args.engine_key)
        super().__init__(app, ours.directory, args.engine, args)
        self.ours, self.target = ours, f"{ours.directory}/engine"

    def build_now(self):
        old = self.ours
        calls, self.dropped = oneprocess.make_plan(old.calls, old.outside(), old.target, self.target, f"{self.directory}/plan", old.flags.split())
        self.count = len(calls)
        limit = min(OUR_SECONDS, max(60, round(TIMES * old.time["build"])))
        with self.timed("build"):
            code, out, said = self.ends(self.sandboxed([self.compiler, "x.rs", f"-j{JOBS}"]), {**self.outside(), "DERUST_WORLD": f"{self.directory}/plan"}, limit)
        self.said = said + out
        self.why = None if code == 0 and "panicked at" not in self.said else self.said if code != 0 and self.said.startswith("error: more than") else oneprocess.cause(self.said)
        oneprocess.link_programs(calls, old.target, self.target)
        moved = {target: program.replace(f"{old.target}/", f"{self.target}/") for target, program in old.build()[0].items()}
        planned = {call.file().replace(f"{old.target}/", f"{self.target}/") for call in calls if not call.runs}
        return {target: program for target, program in moved.items() if program in planned}, {}


def failing_tests(engine, target, program):
    """What the engine's program gives for the tests that pass with the program of the wrapper, each looked at again by itself: their number, failures, and those that fail only now and then."""
    ours = engine.ours
    wanted = cratetests.passed(ours.tests(ours.build()[0][target])[0])
    engine.skips[program] = ours.skips.get(ours.build()[0][target], [])
    engine.allowed[program] = ours.allowed.get(ours.build()[0][target], cratetests.RUN_SECONDS)
    found, code, output = engine.tests(program)
    failures, unsteady = [], []
    bad = [test for test in wanted if found.get(test) != "ok"]
    for test in bad[: cratetests.MANY]:
        good, said = engine.one_test(program, test)
        if good and not found.get(test):
            continue  # another one ended the program
        failed, theirs, runs, why = cratetests.side_by_side((engine, program), (ours, ours.build()[0][target]), test)
        counts = f"by itself it fails {failed} of {runs} times, with the wrapper {theirs} of {runs}"
        if cratetests.differs(failed, theirs, runs):
            failures.append([target, test, f"{counts}\n{(why or said)[-1500:]}"])
        else:
            unsteady.append([target, test, f"{cratetests.ONLY_OURS if failed and not theirs else ''}{found.get(test) or 'it did not run'}; {counts}"])
    if len(bad) > cratetests.MANY:
        failures.append([target, f"{len(bad) - cratetests.MANY} more tests", "not looked at one by one"])
    if code not in (0, 101) and ours.tests(ours.build()[0][target])[1] in (0, 101):
        failures.append([target, cratetests.WHOLE, f"{cratetests.how_it_ended(code)}\n{output[-1500:]}"])
    return len(wanted), failures, unsteady


def engine_builds(app, args, ours):
    """Builds it once: the engine, its programs, and what went wrong, if anything did."""
    engine = Engine(app, args, ours)
    shutil.rmtree(engine.target, ignore_errors=True)
    programs, _ = engine.build()
    missing = [target for target, program in programs.items() if not os.path.exists(program)]
    return engine, programs, engine.why or (f"it says nothing, but does not make {missing[0]}" if missing else "")


def try_engine(app, args, ours):
    """What the engine makes of all that the wrapper has built: right, wrong, `now and then` if that differs from one time to the next, or not tried, and why."""
    result = {"compiler": args.engine_key}
    if args.O:
        return {**result, "verdict": "not tried", "why": "-O"}
    tried, tests, failures, runs, unsteady, idle = [], None, [], [], [], []
    try:
        for _ in range(TRIES):
            engine, programs, wrong = engine_builds(app, args, ours)
            tried.append((engine, wrong))
            if not wrong and tests is None:
                tests = 0
                for target, program in programs.items():
                    count, failed, sometimes = failing_tests(engine, target, program)
                    tests, failures, unsteady = tests + count, failures + failed, unsteady + sometimes
                # A program that the wrapper has not built is not there on either side.
                runs = compare_runs(app, ours, engine, idle)
    except oneprocess.NotTried as reason:
        return {**result, "verdict": "not tried", "why": str(reason)}
    except Exception as problem:  # of these scripts: it must not cost the result of the wrapper
        return {**result, "verdict": "not tried", "why": f"no plan: {problem!r}", "said": traceback.format_exc()[-3000:]}
    engine, wrong = next((x for x in tried if x[1]), tried[0])
    good = sum(not wrong for _, wrong in tried)
    result.update(calls=engine.count, left_out=engine.dropped, tries=[good, TRIES], seconds=[round(ours.time["build"], 1), round(min(engine.time["build"] for engine, _ in tried), 1)])
    result.update({"tests": tests or 0, "failures": failures, "runs": runs, "unsteady": unsteady, "not compared": idle, "said": engine.said[-3000:] if wrong else "", "hangs": [path for engine, _ in tried for path in engine.hangs]})
    why = "a test fails" if failures else "a command says something else" if runs else wrong
    verdict = "wrong" if failures or runs or not good else "now and then" if wrong else "right"
    return {**result, "verdict": verdict, "why": why}


def compare(app, args, directory):
    """The result for one app, as it goes into its file."""
    if not cratetests.unpack(f"{app.name}-{app.version}", f"{directory}/source"):
        return {"verdict": "out", "why": "not fetched"}
    theirs, ours = Built(app, directory, "rustc", args), Built(app, directory, args.compiler, args)
    ours.flags = UNCHECKED if args.unchecked else ""
    ours.noted = ours.flags
    ours.calls = f"{directory}/calls" if args.engine and not args.O else None
    kept = read_kept(app, args)
    if kept:
        with open(f"{directory}/source/Cargo.lock", "w") as f:
            f.write(kept["manifests"]["Cargo.lock"])
    problem = theirs.resolve()
    if problem:
        return {"verdict": "out", "why": problem}
    # Our default says that the processor has more, and some crates need others for that: smol came to `aesni` in this way, 28 December 2026.
    # If this fails, the build does and says why.
    ours.cargo("fetch", "--target", cratetests.HOST)
    # What the crates took last time; a compilation that was stopped says nothing about that.
    known = {**(kept["crates"] if kept else {}), **(read_result(app, args) or {}).get("crates", {})}
    ours.limits = {crate: limit_of(seconds) for crate, seconds in known.items()}
    before = {}
    try:
        if not kept:
            raise Doubt
        result = compare_with_kept(app, theirs, ours, kept)
        before, crates = kept["time"], kept["crates"]
    except Doubt as doubt:
        result = compare_both(app, args, theirs, ours, doubt.args[0] if doubt.args else [])
        crates = theirs.crates
    result["slow crates"] = {name: [crates[name], seconds] for name, seconds in ours.crates.items() if name in crates and is_slow(crates[name], seconds)}
    result["crates"] = {name: time_to_keep(seconds, known.get(name), result.get("missing")) for name, seconds in ours.crates.items()}
    # `seconds`: the two builds, for the table. That of rustc may be an old one.
    result["seconds"] = [round(before.get("build", theirs.time["build"])), round(ours.time["build"])]
    result["kept"] = bool(before)
    result["crashes"] = ours.crashes
    result["other crates"] = [sorted((set(kept["built"]) if before else theirs.built) - ours.built), sorted(ours.built - (set(kept["built"]) if before else theirs.built))] if ours.finished else []
    result["hangs"] = ours.hangs
    result["same processor"] = not before or "processor" in kept
    result["compiled again"] = ours.again
    result["time"] = {f"{name}, {what}": round(seconds, 1) for name, project in (("rustc", theirs), ("derust", ours)) for what, seconds in project.time.items()}
    if args.engine:
        ours.flags = UNCHECKED if args.unchecked else ""  # `compare_both` may have built without borrowck last
        result["engine"] = try_engine(app, args, ours)
    return result


def compare_both(app, args, theirs, ours, failed=()):
    """Builds rustc's side too. What of ours is there already is not built again. `failed`: [target, test, what it said] of ours a moment ago: how often such a test fails is counted, even if it does not now."""
    both = cratetests.Comparison(theirs, ours)
    if not theirs.built:
        return {"verdict": "out", "why": first_error(theirs)}
    keep(app, args, theirs, both)
    both.run_ours()
    told = {tuple(x[:2]) for x in (*both.failures, *both.unsteady)}
    for target, test, said in failed:
        if (target, test) in told:
            continue
        if test in both.wanted.get(target, []) and target in ours.build()[0]:
            both.count_failures(target, ours.build()[0][target], test, "it failed a moment ago", said)
        else:
            both.unsteady.append((target, test, f"it failed a moment ago: {said[-200:]}"))
    # Where cargo is content, what is not there is a crate that is not needed for the processor that our default supposes.
    # So is one that cargo has not even asked for where nothing of ours has failed (what rustc cannot build either fails here, too).
    missing = [] if ours.finished else sorted(theirs.built - ours.built)
    if missing and not own_errors(theirs, ours) and theirs.errors:
        asked = {crate.split()[2] for crate in ours.read_times() if len(crate.split()) > 2}
        missing = [target for target in missing if target.split()[1].replace("-", "_") in asked]
    result = {"targets": len(theirs.built), "missing": missing, "errors": own_errors(theirs, ours), "tests": both.count, "good": both.good,
              "failures": [[target, test, said[-2500:] or "(it says nothing)"] for target, test, said in both.failures]}
    ends, with_rustc = both.bad_ends()
    result.update({"bad ends": ends, "bad ends with rustc too": with_rustc, "unsteady": both.unsteady, "slow tests": both.slow, "skipped": both.skipped, "too long": both.too_long, "dropped": theirs.dropped, "rejected by both": sorted(set(ours.errors) & set(theirs.errors))})
    result["not compared"] = [] if builds_itself(app, missing) else list(app.commands)
    result["runs"] = compare_runs(app, theirs, ours, result["not compared"]) if builds_itself(app, missing) else []
    if missing:
        ours.flags = UNCHECKED
        ours.build()
        result["missing without borrowck"] = sorted(theirs.built - ours.built)
        result["errors without borrowck"] = own_errors(theirs, ours)
        if not ours.errors and result["missing without borrowck"]:
            result["said"] = ours.said[-3000:]
    result["verdict"] = "fails" if missing or ends or result["runs"] or both.good < both.count else "ok"
    return result


def library_name(app):
    """The name of the library that the program has itself."""
    sources = f"{APPS}/cargo/registry/src"
    for registry in os.listdir(sources) if os.path.isdir(sources) else []:
        path = f"{sources}/{registry}/{app.name}-{app.version}/Cargo.toml"
        if os.path.exists(path):
            section = re.search(r"^\[lib\]\n((?:(?!\[).*\n)*)", open(path).read(), re.M)
            name = section and re.search(r'^name = "(.*)"', section[1], re.M)
            if name:
                return name[1]
    return app.name.replace("-", "_")


def builds_itself(app, missing):
    """Its library and its programs are there; what lacks are tests, examples, or what only those need."""
    library = library_name(app)
    return not [x for x in missing if not x.endswith("(tests)") and (x.startswith("bin ") or x.split(" ", 1)[-1] == library)]


def one(args):
    """Compares one app and writes its result. The folder of what is built goes; the sources of what fails stay."""
    use_images_of(args.key)
    set_engine(args)
    app = read_app(args.line)
    waited = round(time.time() - float(os.environ.get(ASKED, time.time())), 1)
    directory = f"{APPS}/work/{app.name}{'-O' if args.O else ''}"
    shutil.rmtree(directory, ignore_errors=True)
    os.makedirs(directory)
    result = {"app": args.line, "compiler": args.key, "at": time.strftime("%Y-%m-%d %H:%M"), **compare(app, args, directory)}
    result.setdefault("time", {})["waiting for busy"] = waited
    write_json(result_file(app, args), result)
    print(summary(app, result), flush=True)
    if args.keep:
        return
    if result["verdict"] != "fails":
        shutil.rmtree(directory)
        return
    for name in os.listdir(directory):
        if name != "source":
            path = f"{directory}/{name}"
            shutil.rmtree(path) if os.path.isdir(path) else os.remove(path)


def use_images_of(key):
    """Each compiler has a folder of its own: one folder keeps only the images of the last few, and others may be at work beside us."""
    cratetests.CACHE = os.environ["DERUST_CACHE"] = f"{APPS}/std/{key}"


def make_images(compiler):
    """Makes all images of the library now: in the sandbox nothing can be written there."""
    use_images_of(key_of(compiler))
    os.makedirs(cratetests.CACHE, exist_ok=True)
    os.utime(cratetests.CACHE)
    for folder in os.scandir(f"{APPS}/std"):
        if time.time() - folder.stat().st_mtime > 2 * 86400:
            shutil.rmtree(folder.path)
    subprocess.run([compiler, "--make-std", cratetests.HOST], check=True, stdin=subprocess.DEVNULL)


def why(args):
    """Prints the messages of a build with our compiler, and for a compiler that died the command that did it."""
    make_images(os.path.abspath(args.compiler))
    app = next(app for app in read_list() if app.name == args.name)
    directory = f"{APPS}/work/why-{app.name}"
    shutil.rmtree(directory, ignore_errors=True)
    os.makedirs(directory)
    cratetests.unpack(f"{app.name}-{app.version}", f"{directory}/source")
    project = Built(app, directory, os.path.abspath(args.compiler), args)
    problem = project.resolve()
    if problem:
        sys.exit(problem)
    project.flags = args.flags
    os.makedirs(f"{directory}/failed")
    with open(f"{directory}/wrapper", "w") as f:
        f.write(KEEPER)
    code, _, said = project.cargo("build", "--keep-going", *project.library(), "--bins", "--examples", "--tests", "-j", JOBS, *project.options, *project.asked)
    errors = [part for part in re.split(r"\n(?=error)", said) if part.startswith("error")]
    for part in errors:
        print(part[: args.length], end="\n\n")
    if code and not errors:
        # What runs cargo has failed, for example because the sandbox could not mount a folder (`cargo` in $APPS must not be a link), or it was too slow.
        sys.exit(f"apps.py: cargo ended with {code} and named no error:\n{said[-args.length:]}")
    if not code:
        print(f"built, in {directory}")


def again(args):
    """Compiles the crates that failed in `why` once more, without cargo and what it builds before them. `args.crates`: only these."""
    directory = f"{APPS}/work/why-{args.name}"
    compiler = os.path.abspath(args.compiler)
    use_images_of(key_of(compiler))
    environment = {"PATH": f"{cratetests.toolchain()}/bin:/usr/bin:/bin", "HOME": f"{directory}/tmp", "TMPDIR": f"{directory}/tmp", "DERUST": compiler, "DERUST_CACHE": cratetests.CACHE}
    for name in sorted(os.listdir(f"{directory}/failed")):
        crate = name.rsplit("-", 1)[0]
        if args.crates and crate not in args.crates:
            continue
        with open(f"{directory}/failed/{name}") as f:
            script = re.sub(r"--(error-format|json)=\S+ ", "", f.read())
        command = cratetests.sandboxed(["bash", "-c", script], directory, [cratetests.CARGO_HOME, cratetests.CACHE, os.path.dirname(compiler)])
        done = subprocess.run(command, capture_output=True, text=True, errors="replace", env=environment, timeout=cratetests.RUN_SECONDS, stdin=subprocess.DEVNULL)
        print(f"-- {name}: {done.returncode}\n{(done.stdout + done.stderr)[: args.length]}", flush=True)


# ---- all of them ----


def result_file(app, args):
    unchecked = "-unchecked" if args.unchecked else ""
    return f"{APPS}/results/{app.name}-{app.version}{'-O' if args.O else ''}{unchecked}.json"


def read_result(app, args):
    try:
        with open(result_file(app, args)) as f:
            return json.load(f)
    except FileNotFoundError:
        return None


def is_done(app, args):
    """Is there a result for this very line? What rustc does not build stays out with every compiler."""
    known = None if args.fresh else read_result(app, args)
    return bool(known) and known["app"] == line_of(app) and (known["verdict"] == "out" or known["compiler"] == args.key and (not args.engine or known.get("engine", {}).get("compiler") == args.engine_key))


def take(file):
    """The next line of the list that all jobs of a run share, or nothing."""
    with open(file, "r+") as f:
        fcntl.flock(f, fcntl.LOCK_EX)
        first, _, rest = f.read().partition("\n")
        f.seek(0)
        f.write(rest)
        f.truncate()
    return first


def has_room():
    return shutil.disk_usage(APPS).free >= FREE


def wait_for_room():
    """Before a job is asked for, so that nobody waits for this run while it waits for the disk."""
    if not has_room():
        print(f"-- waits for room on the disk: {shutil.disk_usage(APPS).free >> 30} GB are free, {FREE >> 30} are wanted", flush=True)
        while not has_room():
            time.sleep(60)
        print("-- goes on", flush=True)
    timings = f"{os.path.dirname(BUSY)}/target/timings"
    while FILLER and not stopping.is_set() and (os.path.exists(FILLER) or os.path.isdir(timings) and any("." in name for name in os.listdir(timings))):
        time.sleep(5)


def some(args):
    """Compares programs of the list, one after the other, until the job is old enough. After each it says so to `run`."""
    started = time.time()
    while time.time() - started < SHARE_SECONDS and has_room() and (line := take(args.list)):
        app = read_app(line)
        print(f"== {app.name} {app.version}", flush=True)
        problem = compare_apart(app, args)
        print(f"{REPORT}{json.dumps([app.name, problem])}", flush=True)
        os.environ[ASKED] = str(time.time())  # only the first one has waited


def options(args):
    return [*(["-O"] if args.O else []), *(["--keep"] if args.keep else []), *(["--fresh"] if args.fresh else []), *(["--unchecked"] if args.unchecked else []), *(["--engine", args.engine] if args.engine else [])]


def compare_apart(app, args):
    """Compares one app in a process of its own; what went wrong with that, or nothing."""
    version, said = fetch(app.name, f"={app.version}")
    if not version:
        return said.strip()[-300:]
    command = [sys.executable, os.path.abspath(__file__), "one", args.compiler, line_of(app), args.key, *options(args)]
    one_app = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", stdin=subprocess.DEVNULL)
    late = threading.Timer(ONE_SECONDS, one_app.terminate)
    late.daemon = True  # else this process would live on for as long, when nobody reads what it prints any more
    late.start()
    last = collections.deque(maxlen=12)
    try:
        for text in one_app.stdout:
            last.append(text)
            print(text, end="", flush=True)
    except OSError:
        one_app.terminate()
        raise
    late.cancel()
    code = one_app.wait()
    return "" if code == 0 else f"apps.py ends with {code}: {''.join(last)[-600:]}"


jobs = set()  # those that this run has in the queue


stopping = threading.Event()


def end_with_parent():
    """In a job before it begins: if the run is gone, it is told to end."""
    PR_SET_PDEATHSIG = 1
    LIBC.prctl(PR_SET_PDEATHSIG, signal.SIGTERM)


def stop(sig, _):
    """The run is told to end: so are its jobs, and it waits for them."""
    stopping.set()  # else a thread whose job has ended begins the next one
    print(f"-- stopped by signal {signal.Signals(sig).name}, with {len(jobs)} jobs", flush=True)
    for one_job in list(jobs):
        one_job.terminate()
    for one_job in list(jobs):
        with contextlib.suppress(subprocess.TimeoutExpired):
            one_job.wait(30)
    os._exit(128 + sig)


def job(args, todo, tell):
    """One job of the queue, in the line like all others: who jumps it again and again keeps out those that cannot (28 December 2026). Calls `tell` for each program that is done, and returns their number."""
    command = [sys.executable, os.path.abspath(__file__), "some", args.compiler, todo, args.key, *options(args)]
    environment = {**os.environ, "CORES": JOBS, "LATER": "1", "TURN_YIELDS": "1", ASKED: str(time.time())}
    at_work = subprocess.Popen([*([BUSY] if os.path.exists(BUSY) else []), *command], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", stdin=subprocess.DEVNULL, env=environment,
                               preexec_fn=end_with_parent if sys.platform == "linux" else None)
    jobs.add(at_work)
    if stopping.is_set():
        at_work.terminate()
    count, last = 0, collections.deque(maxlen=12)
    for text in at_work.stdout:
        if text.startswith(REPORT):
            tell(*json.loads(text[len(REPORT) :]))
            count += 1
        last.append(text)
    at_work.wait()
    jobs.discard(at_work)
    if at_work.returncode != 0:
        print(f"a job ended with {at_work.returncode}: {''.join(last)[-600:]}", flush=True)
    return count


def compare_all(wanted, args):
    """Has jobs compare all of `wanted`: {name: what went wrong with that, or nothing}. One that a job took and then did not tell of is not in it."""
    todo, told, lock = f"{APPS}/todo", {}, threading.Lock()
    with open(todo, "w") as f:
        f.writelines(line_of(app) + "\n" for app in wanted)
    apps = {app.name: app for app in wanted}

    def tell(name, problem):
        with lock:
            told[name] = problem
            print(f"{name}: {problem}" if problem else summary(apps[name], read_result(apps[name], args)), flush=True)

    def work(number):
        in_vain = 0
        while os.path.getsize(todo) and in_vain < 3 and not stopping.is_set():
            wait_for_room()
            in_vain = 0 if job(args, todo, tell) else in_vain + 1

    with concurrent.futures.ThreadPoolExecutor(args.j) as pool:
        list(pool.map(work, range(args.j)))
    return told


def key_of(compiler):
    with open(compiler, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()[:12]


def held(compiler, key):
    """A second name for a compiler, which lasts as long as a run may: from the store of tools/built.py the oldest ones are cleared away, and one was during a run (28 December 2026)."""
    path = f"{APPS}/compilers/{key}/derust"
    os.makedirs(os.path.dirname(path), exist_ok=True)
    if not os.path.exists(path):
        try:
            os.link(compiler, path)
        except OSError:
            shutil.copy2(compiler, f"{path}.new")
            os.replace(f"{path}.new", path)
    os.utime(os.path.dirname(path))
    for folder in os.scandir(f"{APPS}/compilers"):
        if time.time() - folder.stat().st_mtime > 2 * 86400:
            shutil.rmtree(folder.path)
    return path


def set_engine(args):
    if args.engine:
        args.engine = os.path.abspath(args.engine)
        args.engine_key = key_of(args.engine)


def is_old(result, args):
    """Is the result from another compiler than the one asked about? What rustc does not build is out with all of them."""
    return bool(args.key) and result["verdict"] != "out" and result["compiler"] != args.key


def run(args):
    args.compiler = os.path.abspath(args.compiler)
    args.key = key_of(args.compiler)
    set_engine(args)
    for folder in ("work", "results", "rustc", "cargo"):
        os.makedirs(f"{APPS}/{folder}", exist_ok=True)
    lock = open(f"{APPS}/lock", "w")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        sys.exit(f"apps.py: another run is at work in {APPS}")
    args.compiler = held(args.compiler, args.key)
    if args.engine:
        args.engine = held(args.engine, args.engine_key)
    for compiler in dict.fromkeys([args.compiler, args.engine or args.compiler]):
        make_images(compiler)
    if args.engine:
        oneprocess.make_images(args.engine, f"{APPS}/work/engine-images")
    apps = [app for app in read_list() if not args.names or app.name in args.names]
    wanted = [app for app in apps if args.again or not is_done(app, args)]
    print(f"{len(wanted)} of {len(apps)} to do", flush=True)
    for sig in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
        signal.signal(sig, stop)
    told = compare_all(wanted, args)
    problems = [f"{app.name}: {told.get(app.name, 'its job ended before it')}" for app in wanted if told.get(app.name, "lost")]
    show_results(args)
    if problems:
        sys.exit(f"\napps.py: {len(problems)} of {len(wanted)} were NOT compared:\n" + "\n".join(problems))


def told_unsteady(tests):
    only = sum(cratetests.ONLY_OURS in how for _, _, how in tests)
    return f"{len(tests)} tests fail only now and then" + (f", {only} of them {cratetests.ONLY_OURS.strip(': ')}" if only else "")


def summary(app, result):
    if result["verdict"] == "out":
        return f"{'out':6}{app.name:24}{app.version:12}{result['why'].splitlines()[0][:110] if result['why'] else ''}"
    built = result["targets"] - len(result["missing"])
    checked = len(result["missing"]) - len(result.get("missing without borrowck", []))
    more = f", {checked} only without borrowck" if checked else ""
    more += f", {len(result['runs'])} commands differ" if result["runs"] else ""
    more += f", {len(result['bad ends'])} test programs crash or have no end" if result.get("bad ends") else ""
    more += f", {told_unsteady(result['unsteady'])}" if result.get("unsteady") else ""
    more += "".join(f", {'right, but ' if result['verdict'] == 'ok' else ''}slow: {target} {ours / max(theirs, 0.1):.1f} times rustc's {theirs:.0f} s" for target, theirs, ours in result.get("slow tests", []))
    more += "".join(f", stopped, stacks in {path}" for path in [*result.get("hangs", []), *result.get("engine", {}).get("hangs", [])])
    more += f", took too long at first: {'; '.join(result['compiled again'])}" if result.get("compiled again") else ""
    more += "".join(f", without {len(tests)} tests that rustc's {target} dies of or hangs in" for target, tests in result.get("skipped", {}).items())
    more += f", needs {' '.join(result['other crates'][1]) or 'nothing'} in place of {' '.join(result['other crates'][0])}"[:200] if any(result.get("other crates", [])) else ""
    more += f", {len(result['too long'])} test programs not run: too long with rustc, too" if result.get("too long") else ""
    more += f", {len(result['not compared'])} commands not compared" if result.get("not compared") else ""
    more += f", without {len(result['dropped'])} dependencies" if result.get("dropped") else ""
    if "engine" in result:
        more += f", engine: {result['engine']['verdict']}" + (" in what the wrapper has built" if built < result["targets"] and result["engine"]["verdict"] == "right" else "") + (f" ({result['engine']['seconds'][1]} s)" if "seconds" in result["engine"] else "")
        more += f", engine: {told_unsteady(result['engine']['unsteady'])}" if result["engine"].get("unsteady") else ""
    return f"{result['verdict']:6}{app.name:24}{app.version:12}{built:4} of {result['targets']:4} targets {result['good']:5} of {result['tests']:5} tests {result['seconds'][0]:5} s {result['seconds'][1]:5} s{more}"


def cause(error):
    """The first line of an error without its names, so that the same ones come together."""
    first = next((x for x in error.splitlines() if x.strip()), "")
    first = re.sub(r"[^ \"]*/registry/src/[^/]*/", "", first)
    return re.sub(r"`[^`]*`", "`_`", re.sub(r"\d+", "N", first))[:150]


def causes(app, result):
    """(cause, where) for all that is wrong with one app."""
    unchecked = result.get("errors without borrowck", {})
    for target, error in result["errors"].items():
        kind = "" if target in unchecked else "BORROWCK "
        yield kind + cause(error), f"{app.name}: {target}"
    for target, test, said in result["failures"]:
        if "does not compile" not in said:
            yield "a test fails", f"{app.name}: {target}: {test}"
    for different in result["runs"]:
        yield "a command says something else", f"{app.name}: {different['command']}"
    if result["missing"] and not result["errors"]:
        yield "no message", app.name


def print_blockers(failing, count):
    """The crates with errors of their own: in how many programs, and in how many nothing else is wrong."""
    blocked, alone = collections.Counter(), collections.Counter()
    for result in failing:
        crates = {target.split("(")[0].strip() if not target.startswith("`") else target for target in result["errors"]}
        blocked.update(crates)
        if len(crates) == 1:
            alone.update(crates)
    print("\nprograms  only this  crate with an error")
    for crate, programs in blocked.most_common(count):
        print(f"{programs:8} {alone[crate]:10}  {crate}")


def print_crashes(results):
    """The places in our compiler where it crashed, each with the programs that show it."""
    places = collections.defaultdict(set)
    for result in results:
        for text in [*result.get("crashes", []), *re.findall(r"error: (?:internal compiler error|the compiler crashed|the compiler could not decide)[^\n]*", result.get("engine", {}).get("said", ""))]:
            place = re.search(r"src/[\w/]+\.rs:\d+", text)
            places[(place[0] if place else "?") + "  " + cause(text)].add(read_app(result["app"]).name)
    if places:
        print(f"\n{len(places)} places where the compiler crashes")
    for place, names in sorted(places.items(), key=lambda x: -len(x[1])):
        print(f"{len(names):4}  {place}\n        {' '.join(sorted(names)[:12])}")


def print_engine(results):
    """What the engine made of the programs, and its failures by cause."""
    tried = [result for result in results if "engine" in result]
    if not tried:
        return
    counts, groups = collections.Counter(result["engine"]["verdict"] for result in tried), collections.defaultdict(list)
    for result in tried:
        engine, name = result["engine"], read_app(result["app"]).name
        if engine["verdict"] != "right":
            places = [f"{name}: {target}: {test}" for target, test, _ in engine.get("failures", [])] + [f"{name}: {run['command']}" for run in engine.get("runs", [])]
            groups[engine["verdict"], cause(engine["why"])] += places or [name]
        for left_out in engine.get("left_out", []):
            groups["left out", cause(left_out)].append(f"{name}: {left_out}")
    print("\nthe engine, one process for all crates: " + ", ".join(f"{count} {verdict}" for verdict, count in counts.most_common()))
    for (verdict, what), places in sorted(groups.items(), key=lambda x: -len(x[1])):
        print(f"\n{len(places)}: {verdict}: {what}")
        for place in places[:6]:
            print(f"      {place[:150]}")
    right = [result["engine"]["seconds"] for result in tried if result["engine"]["verdict"] == "right"]
    if right:
        mute = sum(result["engine"]["verdict"] == "right" and not result["engine"]["tests"] and SEPARATOR not in result["app"] for result in tried)
        print(f"\n{sum(result['engine'].get('tests', 0) for result in tried)} tests ran with its programs; {mute} of those that are right have neither tests nor commands, so they are only built")
        print(f"\nbuilds of those that are right: {sum(x[0] for x in right):.0f} s with a process for each crate, {sum(x[1] for x in right):.0f} s with one for all")


def read_owners():
    """Who has which cause, as the table in the repository says."""
    if not os.path.exists(TABLE):
        return {}
    rows = [line.split("\t") for line in open(TABLE).read().splitlines()]
    return {row[1]: row[0] for row in rows if len(row) == 4 and row[0] not in ("", "who")}


def place_of(where):
    """`PROGRAM: TARGET..` without the program."""
    return where.split(": ")[1] if ": " in where else where


def write_table(args):
    """The results for the repository: the causes, most programs first, and the programs."""
    compilers = {result["compiler"] for result in (read_result(app, args) for app in read_list()) if result and result["verdict"] != "out"}
    if len(compilers) > 1:
        sys.exit(f"apps.py: the results are of {len(compilers)} compilers, {' '.join(sorted(compilers))}: a table of them would say nothing")
    owners, programs, places, counts = read_owners(), [], collections.defaultdict(set), collections.Counter()
    for app in read_list():
        result = read_result(app, args)
        if not result:
            continue
        itself = result["verdict"] != "out" and builds_itself(app, result["missing"])
        counts[result["verdict"]] += 1
        counts["build themselves"] += itself
        counts["of those say something else"] += itself and bool(result["runs"])
        found = list(causes(app, result)) if result["verdict"] == "fails" else []
        blockers = ", ".join(sorted({place_of(where) for _, where in found}))
        programs.append(f"{app.name}\t{app.version}\t{result['verdict']}\t{'builds' if itself else '-'}\t{blockers}\n")
        for what, where in found:
            places[f"{place_of(where)}: {what}"].add(app.name)
    with open(TABLE, "w") as file:
        file.write("# Written by `tools/apps.py table` from the last run. Only the first column is written by hand: who works on the cause.\n")
        file.write("# " + ", ".join(f"{count} {name}" for name, count in counts.items()) + "\n\nwho\tcause\tprograms\twhich\n")
        for reason, names in sorted(places.items(), key=lambda x: (-len(x[1]), x[0])):
            file.write(f"{owners.get(reason, '')}\t{reason}\t{len(names)}\t{' '.join(sorted(names))}\n")
        file.write("\nprogram\tversion\tverdict\tlibrary and programs\tcrates with errors\n" + "".join(programs))


def print_times(results):
    """The sums of what `one` measured, and what our compiler needs longest for. Only of programs where all is well: what we reject
    is over early, and would make us look fast."""
    results = [result for result in results if result["verdict"] == "ok"]
    sums = collections.Counter()
    for result in results:
        sums.update(result.get("time", {}))
    if not sums:
        return
    print(f"\nseconds, the {len(results)} programs that match together; rustc's side is an old one for {sum(bool(result.get('kept')) for result in results)} of them")
    for what, seconds in sums.most_common():
        print(f"{seconds:8.0f}  {what}")
    built = [(result["app"].split(SEPARATOR)[0], *result["seconds"]) for result in results if "seconds" in result]
    print_slow("builds of ours that took longest", sorted(built, key=lambda build: -build[2])[:10])
    print_slow("builds that take us longer than half of rustc's time", [build for build in built if is_slow(*build[1:])])
    crates = {}
    for result in results:
        for name, (theirs, ours) in result.get("slow crates", {}).items():
            crates[name] = max(crates.get(name, (0, 0)), (ours, theirs))
    print_slow("crates that take us longer than half of rustc's processor time", [(name, theirs, ours) for name, (ours, theirs) in crates.items()])


def print_slow(title, rows):
    """`rows`: (what, seconds of rustc, seconds of derust)."""
    if rows:
        print(f"\n{title}\n  derust    rustc")
    for name, theirs, ours in sorted(rows, key=lambda row: -row[2]):
        print(f"{ours:6.1f} s {theirs:6.1f} s  {name}")


def show(args):
    args.key = args.compiler and key_of(args.compiler)
    show_results(args)


def show_results(args):
    """The results of all programs. `args.key`: the compiler that they are from, and `args.engine_key` the engine; what others have left there is `not yet`, and counts for nothing. None: all of them."""
    engine_key = getattr(args, "engine_key", None)
    counts, groups, failing, results = collections.Counter(), collections.defaultdict(list), [], []
    for app in read_list():
        result = read_result(app, args)
        if not result:
            counts["to do"] += 1
            continue
        if is_old(result, args):
            counts["not yet"] += 1
            continue
        if result["verdict"] == "out" or engine_key and result.get("engine", {}).get("compiler") != engine_key:
            result.pop("engine", None)
        results.append(result)
        counts[result["verdict"]] += 1
        if args.verbose or result["verdict"] == "fails":
            print(summary(app, result))
        if result["verdict"] == "fails":
            failing.append(result)
            for what, where in causes(app, result):
                groups[what].append(where)
    for what, places in sorted(groups.items(), key=lambda x: -len(x[1])):
        print(f"\n{len(places)}: {what}")
        for place in places[: None if args.verbose else 6]:
            print(f"      {place[:150]}")
    unsteady = [f"{read_app(result['app']).name}{side}: {target}: {test}: {str(how).strip()[:220]}" for result in results for side, part in (("", result), (" (engine)", result.get("engine", {}))) for target, test, how in part.get("unsteady", [])]
    count = lambda key: sum(bool(result.get(key)) for result in results)
    print(f"\nnot everything was looked at: {count('not compared')} programs with commands that say something else each time with rustc, or that need what is not built; "
          f"{count('too long')} with test programs that take rustc's more than {cratetests.MOST} s; {sum(len(tests) for result in results for tests in result.get("skipped", {}).values())} tests that rustc\'s program dies of or hangs in; {count('dropped')} without a dependency that is not here; {count('bad ends with rustc too')} with test programs that end badly with rustc too; {count('rejected by both')} with targets that both reject")
    if unsteady:
        print(f"\n{len(unsteady)} tests failed only now and then, and are not counted above")
        for line in unsteady[: None if args.verbose else 20]:
            print(f"      {' / '.join(line.splitlines())[:300]}")
    print_blockers(failing, None if args.verbose else 40)
    print_crashes(results)
    print_engine(results)
    print_times(results)
    for what, keys in (("compilers", collections.Counter(result["compiler"] for result in results if result["verdict"] != "out")), ("engines", collections.Counter(result["engine"]["compiler"] for result in results if "engine" in result))):
        if len(keys) > 1:
            print(f"\nMIXED: these are results of {len(keys)} {what}: " + ", ".join(f"{count} of {key}" for key, count in keys.most_common()))
    print("\n" + ", ".join(f"{count} {verdict}" for verdict, count in counts.most_common()))


def parse():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    actions = parser.add_subparsers(dest="action", required=True)
    actions.add_parser("add").add_argument("names", nargs="+")
    running, showing, single, several = actions.add_parser("run"), actions.add_parser("show"), actions.add_parser("one"), actions.add_parser("some")
    running.add_argument("compiler")
    running.add_argument("names", nargs="*")
    running.add_argument("-j", type=int, default=3)
    running.add_argument("--again", action="store_true")
    for name in ("compiler", "line", "key"):
        single.add_argument(name)
        several.add_argument("list" if name == "line" else name)
    showing.add_argument("compiler", nargs="?")
    writing = actions.add_parser("table")
    asking = actions.add_parser("why")
    asking.add_argument("compiler")
    asking.add_argument("name")
    asking.add_argument("--flags", default="")
    asking.add_argument("--length", type=int, default=3000)
    asking.add_argument("-O", action="store_true")
    repeating = actions.add_parser("again")
    repeating.add_argument("compiler")
    repeating.add_argument("name")
    repeating.add_argument("crates", nargs="*")
    repeating.add_argument("--length", type=int, default=3000)
    for each in (running, single, several):
        each.add_argument("--keep", action="store_true")
        each.add_argument("--fresh", action="store_true")
        each.add_argument("--engine")
    for each in (running, showing, writing, single, several):
        each.add_argument("-O", action="store_true")
        each.add_argument("--unchecked", action="store_true")
    for each in (running, showing):
        each.add_argument("-v", dest="verbose", action="store_true")
    return parser.parse_args()


def main():
    args = parse()
    if args.action == "add":
        os.makedirs(f"{APPS}/work", exist_ok=True)
        add(args.names)
    else:
        {"run": run, "some": some, "one": one, "show": show, "table": write_table, "why": why, "again": again}[args.action](args)


if __name__ == "__main__":
    main()

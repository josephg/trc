#!/usr/bin/env python3
"""What a branch must pass before it goes into a batch, in about three minutes.

    tools/quick.py [COMMIT]                 default: HEAD
    tools/quick.py COMMIT --only real-wasm,split  only the steps with one of these in their name

Builds COMMIT on the test machine and runs a sample of the tests there for every kind of target and
optimisation. The whole tools/check.sh has failed for branches that were tested in only one of these ways.
All our programs run plain and with -O on Linux, and all wrong programs are rejected. For the other ways it is every ninth program and
all tests that COMMIT added or changed since main. Then the tests of the real library, and the scripts of tests/scripts.txt.
Eight steps run at the same time, or as many as -j says, as long as their jobs together are no more than the cores that `busy` has given to this script.
For each one that fails, its first lines are shown and how to run it alone.

The copy of the sources there, ~/src/derust/target/check/quick/COMMIT-PROCESS, is removed at the end.
"""
import argparse
import concurrent.futures
import contextlib
import glob
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import threading
import time

import anywhere
import built
import check
import rustversion  # rustc of the version that we follow

DIRECTORY = "src/derust/target/check/quick"
ROOM = "/scratch/derust/tmp"  # for temporary files, on the fast disk of leaf: one byte at a time takes ten times as long below target/
ROOT_THERE = "/home/seph/src/derust"  # not relative to DIRECTORY, which is behind a link
LINUX = "x86_64-unknown-linux-gnu"
WASM = "wasm32-wasip1"
SAMPLE = 9
OPTIONS = {"-O": "-O", "-O-asserts": "-O -C debug-assertions=on", "-noopt": "-C opt=-all"}
STEP_SECONDS = 400
LONGER = {"compile-cost": 1500}  # it may have to build the release version first, or wait for who does; each of its counts has a limit of its own
ONLY_LEAF = {"compile-cost", "program-cost", "real-cost"}  # counts of instructions, which another processor changes by a few percent
CHANGED_TEST = re.compile(r"^tests/(run|core|panic|realstd|reject)[^/]*/[^/]*\.rs$")
OTHER_SYSTEMS = re.compile(r"^tests/run_(freebsd|linux|libc)/")
FAILURE_LINE = re.compile(r"FAIL|BAD|DIFFERENT|error")
BORING_LINE = re.compile(r"^ok\b|: ok$|\b0 bad$")


# ---- on the machine where this is called ----

def git(*arguments):
    return subprocess.run(["git", *arguments], capture_output=True, text=True, check=True).stdout.strip()


def cores_for(only):
    """How many cores to ask for: 4 for each step, 16 at most. All steps with 32 used 12 of them on average, and took 200 s; with 16 they take 240, and need not wait until the machine is empty."""
    parts = [p for p in only.split(",") if p]
    return min(16, max(8, 4 * len(parts))) if parts else 16


def send_and_run(commit, only, jobs, on=None, wait=None):
    """Copies the commit to a machine for tests and calls this script there."""
    os.chdir(git("rev-parse", "--show-toplevel"))
    commit = git("rev-parse", "--short=8", commit + "^{commit}")
    chosen_here = not (on or os.environ.get("ON") or os.environ.get("DERUST_HOST", "auto") != "auto")
    host = anywhere.host("first" if os.environ.get("LANDING") else "before" if os.environ.get("FIRST") else "test", on, wait)
    base = git("merge-base", "main", commit)
    changed = git("diff", "--name-only", "--diff-filter=AM", base, commit, "--", "tests").splitlines()
    changed = [f for f in changed if CHANGED_TEST.match(f)]
    place = f"{DIRECTORY}/{commit}-{os.getpid()}"  # the same commit may be tested twice at once
    archive = subprocess.Popen(["git", "archive", commit, ".cargo", "core", "tools", "tests", "bench/runtime", "docs/CREEP.md"], stdout=subprocess.PIPE)
    subprocess.run([*anywhere.SSH, host, f"mkdir -p {place} && tar x -m -C {place}"], stdin=archive.stdout, check=True)
    # COMMIT may be older than these.
    subprocess.run(["scp", "-q", __file__, check.__file__, rustversion.__file__, os.path.join(os.path.dirname(os.path.abspath(__file__)), "built.py"), anywhere.__file__, f"{host}:{place}/tools/"], check=True)
    tree = built.tree_of(commit, git)
    call = ["env", f"CORES={cores_for(only)}", f"BUILT_TREE={tree}", *(f"{x}={os.environ[x]}" for x in ("FIRST", "LANDING", "DERUST_BORROWCK") if os.environ.get(x)), f"{ROOT_THERE}/busy", "timeout", str(max(1800 if LONGER.keys() & set(only.split(",")) else 900, 7200 // jobs)), "python3", "tools/quick.py", "--there", commit, "--only", only, "-j", str(jobs)]
    call += ["--changed", *changed]
    print(f"{commit} on {host}, {len(changed)} changed tests", flush=True)
    # Its process id there, for `wait_there`.
    code = wait_there(subprocess.Popen([*anywhere.SSH, host, f"cd {place} && echo $$ > .pid && exec {shlex.join(call)}"]), commit, host, place)
    if code is None:
        print(f"{commit} is on main by now, so its landing has passed: not tested, it had not begun yet", flush=True)
        return 0
    code = anywhere.ended(code, host)
    if code == anywhere.LOST and chosen_here and host != "leaf":  # that machine belongs to somebody who may need it at any time
        print("again on leaf", flush=True)
        return send_and_run(commit, only, jobs, "leaf")
    return code


def wait_there(job, commit, host, place):
    """The exit code of the test, or None if the commit came to main while it still stood in line: then it is taken out of it."""
    landed = lambda: subprocess.run(["git", "merge-base", "--is-ancestor", commit, "main"], capture_output=True).returncode == 0
    known = landed()  # who asks for one that is there already wants it tested
    while True:
        with contextlib.suppress(subprocess.TimeoutExpired):
            return job.wait(60)
        if not known and landed():
            known = True
            out = f'cd {place} && [ ! -e .begun ] && kill "$(cat .pid)" && cd ~ && rm -r "{place}" && echo out'
            if subprocess.run([*anywhere.SSH, host, out], capture_output=True, text=True, stdin=subprocess.DEVNULL).stdout.strip() == "out":
                job.wait()
                return None


# ---- on the machine for tests ----

def room_for_files(root):
    """The folder for temporary files."""
    if not os.path.isdir(os.path.dirname(ROOM)):
        return f"{root}/target/tmp"
    os.makedirs(ROOM, exist_ok=True)
    return ROOM


class Cores:
    """Those that `busy` has given to this script, shared out among its steps. In turn, so that small steps don't keep out a big one."""

    def __init__(self):
        self.all = self.free = int(os.environ.get("CORES") or os.cpu_count())
        self.turn, self.changed = threading.Lock(), threading.Condition()

    @contextlib.contextmanager
    def some(self, wanted):
        count = min(wanted, self.all)
        with self.turn, self.changed:
            self.changed.wait_for(lambda: self.free >= count)
            self.free -= count
        try:
            yield count
        finally:
            with self.changed:
                self.free += count
                self.changed.notify_all()


class Setup:
    """The compiler that is tested, and what the test scripts want to have in their environment."""

    def __init__(self, commit):
        self.commit = commit
        self.root = os.path.expanduser("~/src/derust")
        self.compiler = os.path.abspath("core/target/release/derust")
        self.cores = Cores()
        self.environment = dict(
            os.environ,
            RUSTUP_AUTO_INSTALL="0",
            CARGO_HOME=f"{self.root}/target/cargo-home",
            TMPDIR=room_for_files(self.root),
            ORACLE=f"{self.root}/target/oracle",
            DERUST_CACHE=os.path.abspath("target/std"),
            JOBS="4",
            RUSTC_BOOTSTRAP="1",  # many of our tests need a feature
            CARGO_BUILD_JOBS="4",
            DERUST_COMMIT=self.commit[:8],  # what these sources are, for tests/compile_cost.py
        )

    def shell(self, command, seconds=STEP_SECONDS, **more):
        environment = dict(self.environment, **more)
        # From a file, as the names of many changed tests are too long for one argument: Linux allows 128 KB.
        with tempfile.NamedTemporaryFile("w", dir=self.environment["TMPDIR"], prefix="step-", suffix=".sh") as script:
            script.write(command + "\n")
            script.flush()
            return subprocess.run(["bash", script.name], env=environment, timeout=seconds,
                                  stdin=subprocess.DEVNULL,  # `-` reads all of it
                                  stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")

    def build(self):
        if not os.path.exists("target/bench"):
            os.makedirs("target", exist_ok=True)
            os.symlink(f"{self.root}/target/bench", "target/bench")
        # Not the build that is shipped, which takes minutes: `landing.py full` tests that one.
        # Of each commit there is one for all who test it, see tools/built.py.
        done = self.shell(self.built("iter"))
        if done.returncode != 0:
            sys.exit(f"{check.first_errors(done.stdout)}\nBUILD FAILED: does not compile")
        compiler = done.stdout.split()[-1]
        with open(f"{os.path.dirname(compiler)}/log") as f:
            said = f.read()
        if "warning: unused" in said:
            sys.exit(f"{check.first_errors(said)}\nBUILD FAILED: something is unused, which is not allowed")
        os.makedirs(os.path.dirname(self.compiler), exist_ok=True)
        shutil.copy2(compiler, self.compiler)

    def built(self, profile):
        """The command that prints the path of the compiler, and builds it if nobody has."""
        tree = os.environ.get("BUILT_TREE")
        return f"python3 tools/built.py {self.commit[:8]} --here --inside --from . --profile {profile}" + (f" --tree {tree}" if tree else "")

    def make_images(self):
        """Has the images of the real library made before many steps want them: tests may neither write so much nor run so long."""
        targets = self.shell(f"{self.compiler} --print target-list").stdout.split()
        done = self.shell(f"{self.compiler} --make-std {' '.join(targets)}")
        if done.returncode != 0:
            sys.exit(f"{done.stdout[-3000:]}\nTHE IMAGES OF THE REAL LIBRARY FAIL")
        # On simbox a link to a folder below /tmp. Without that folder wasmtime runs nothing.
        cache = os.path.expanduser("~/.cache/wasmtime")
        if os.path.islink(cache):
            os.makedirs(os.path.realpath(cache), exist_ok=True)


def files(*patterns):
    return sorted(f for p in patterns for f in glob.glob(p))


def sample(names, changed, prefix):
    chosen = names[::SAMPLE] + [f for f in changed if f.startswith(prefix)]
    return sorted(set(chosen))


def changed_to_run(changed):
    return [f for f in changed if f.startswith(("tests/run", "tests/core"))]


def all_steps(setup, changed):
    """[(name, command, more environment)]"""
    compiler = setup.compiler
    directories = ["tests/run*/*.rs", "tests/lifetimes/good/*.rs", "tests/core/*.rs", *(f"tests/spec_{x}/*.rs" for x in ("closures", "drop", "macros", "traits"))]
    all_programs = [f for f in files(*directories) if not OTHER_SYSTEMS.match(f)]
    changed_programs = [f for f in changed if not OTHER_SYSTEMS.match(f)]
    programs = shlex.join(sample(all_programs, changed_programs, ("tests/run", "tests/core")))
    for_linux = shlex.join(files("tests/run_linux/*.rs"))
    # All of them: what makes one wrong program pass seldom shows in a sample.
    rejected = shlex.join(files("tests/reject*/*.rs"))
    real_programs = shlex.join(files("tests/realstd/*.rs"))
    # A panic ends the program there.
    for_wasm = shlex.join(f for f in files("tests/realstd/*.rs") if not re.search("unwind|poison|weak_math", f))

    plans = f"{setup.root}/target/plans"  # of real projects, made from what cargo calls
    steps = []
    for name, options in [("", ""), *OPTIONS.items()]:
        for target, short, more in [(LINUX, "linux", for_linux), (WASM, "wasm", "")]:
            # All of our programs here, plain and with -O, as each mended bug has one: a quarter of a minute. Else a sample.
            which = shlex.join(all_programs) if target == LINUX and name in ("", "-O") else programs
            steps.append((f"{short}{name}", f"tests/target.sh {compiler} {target} {which} {more}", {"FLAGS": options, "JOBS": "16" if which != programs else "4"}))
    # Without the places of panics, which on wasm are in globals.
    quiet = shlex.join(check.without_places(shlex.split(programs)))
    steps.append(("wasm-quiet", f"tests/target.sh {compiler} {WASM} {quiet}", {"FLAGS": "--no-panic-messages"}))
    for name, options in [("", ""), ("-O", "-O")]:
        steps.append((f"realtests{name}", f"tools/realtests.sh {compiler}", {"FLAGS": options}))
        steps.append((f"realstd-wasm{name}", f"tests/target.sh {compiler} {WASM} {for_wasm}", {"FLAGS": options}))
        steps.append((f"unwind{name}", f"tests/unwind.sh '{compiler} {options}'", {}))
        steps.append((f"messages{name}", f"tests/messages.sh '{compiler} {options}'", {}))
    for name, options in [("", ""), ("-O", "-O -C debug-assertions=off")]:
        steps.append((f"precompiled{name}", f"tools/precompiled.py -j 4 {compiler} {real_programs} -- {options}", {}))
    for name, options in [("wasm", f"--target {WASM}"), ("wasm-O", f"--target {WASM} -O"), ("mac", "--target aarch64-apple-darwin")]:
        steps.append((f"precompiled-{name}", f"tools/precompiled.py -j 4 {compiler} {programs} -- {options}", {}))
    for target in setup.shell(f"{compiler} --print target-list").stdout.split():
        steps.append((f"threads-{target}", f"python3 tools/hashes.py {compiler} -j 1,8 -t {target} -O {programs}", {}))
    steps.append(("split", f"python3 tools/split.py {compiler} -j 4 {shlex.join(all_programs)} {for_linux}", {}))
    steps.append(("lists", "python3 tools/check.py --faults", {}))
    # The compiler has to compile itself. What check.py does with the result, `selfhost`, takes minutes.
    steps.append(("itself", "cargo build --locked --manifest-path core/Cargo.toml && target/itself/debug/derust --version",
                  {"RUSTC": compiler, "CARGO_TARGET_DIR": os.path.abspath("target/itself")}))
    # The compiler's own. For some time they did not even compile, as nobody ran them.
    steps.append(("unit", "cd core && cargo test --locked", {"CARGO_TARGET_DIR": os.path.abspath("core/target/unit")}))
    steps.append(("one-go", f"python3 tests/one_go.py {compiler}", {}))
    steps.append(("loans", f"python3 tests/loans.py {compiler}", {}))
    steps.append(("invariants", f"python3 tests/invariants.py {compiler}", {}))
    steps.append(("polonius", f"python3 tests/polonius.py {compiler}", {}))
    steps.append(("all-errors", f"python3 tests/all_errors.py {compiler}", {}))
    steps.append(("slow-constants", f"python3 tests/slow_constants.py {compiler}", {}))
    # What small programs do not show: a change made tokio four times as dear, and nothing before the landing said so.
    steps.append(("real-cost", f"python3 tools/realcost.py {compiler}", {}))
    # Many crates in one process, as docs/design/engine.md says.
    steps.append(("projects", f"python3 tests/projects.py {compiler} 10 && python3 tests/projects.py {compiler} 4 --plan {plans}/just.plan", {}))
    steps.append(("many-crates", f"python3 tests/many_crates.py {compiler}", {}))
    steps.append(("makers", f"python3 tests/makers.py {compiler}", {}))
    # It judges crashes itself, as some are known: those are shown and counted there.
    steps.append(("both-ways", f"python3 tests/both_ways.py {compiler}", {"DERUST_STRICT": "1"}))
    if shutil.which("wasmtime"):
        steps.append(("both-ways-wasm", f"python3 tests/both_ways.py {compiler} --target wasm32-wasip1 --every 11", {"DERUST_STRICT": "1"}))
    steps.append(("std-images", f"python3 tests/std_images.py {compiler} killed_alone damaged_below library_stands_on_gone no_room", {}))
    # One process makes the images of several libraries: what is kept of one must not be taken for the next.
    # Then the changed tests with that compiler: what its assertions find shows nowhere else.
    with_asserts = shlex.join(f for f in changed if "/run_freebsd/" not in f)
    cache = os.path.abspath("target/std-asserts")
    # From the store, where the next one who tests this commit finds it. Two steps want it: who comes second leaves it as it is, for a compiler that runs starts itself again by its path.
    asserting = "core/target/asserts/debug/derust"
    take = f"{{ [ -x {asserting} ] || {{ A=$({setup.built('asserts')}) && mkdir -p {os.path.dirname(asserting)} && cp $(tail -1 <<< \"$A\") {asserting}.$$ && touch {asserting}.$$ && {{ ln {asserting}.$$ {asserting} 2>> /dev/null || [ -x {asserting} ]; }} && rm {asserting}.$$; }}; }}"
    steps.append(("asserts", f"{take} && core/target/asserts/debug/derust --make-std {LINUX} {WASM} && BUILT=1 tests/asserts.sh {with_asserts}"
                  f" && python3 tests/projects.py core/target/asserts/debug/derust 3 && python3 tests/projects.py core/target/asserts/debug/derust 2 --plan {plans}/ripgrep.plan",
                  {"DERUST_CACHE": cache, "ASSERTS_CACHE": cache}))
    # All wrong programs with it, half a minute with 8 jobs. The compiler goes on behind an error with numbers that may mean nothing: once a table was read
    # outside of its room in 111 wrong programs, and in no right one. Whichever of the two steps comes first builds it, the other waits for that.
    steps.append(("rejects-asserting", f"{take} && core/target/asserts/debug/derust --make-std {LINUX} && BUILT=1 tests/asserts.sh tests/reject*/*.rs tests/spec_*_err/*",
                  {"DERUST_CACHE": cache, "ASSERTS_CACHE": cache, "JOBS": "8"}))
    # Tests for one system or processor have to compile for the others, too.
    if changed_to_run(changed):
        steps.append(("changed-everywhere", f"python3 tools/hashes.py {compiler} -j 1,8 {shlex.join(changed_to_run(changed))}", {}))
    steps += [(name, command, {}) for when, name, command in check.scripts(compiler) if when == "quick"]
    steps.append(("crates", f"python3 tests/crates.py tests/crates -j 4 {compiler}", {}))
    # The real library has another crate there, which has to be the same with and without checks.
    steps.append(("crates-wasm", f"python3 tests/crates.py tests/crates -j 4 --target {WASM} {compiler}", {}))
    steps.append(("procmac", f"python3 tests/procmac.py {compiler}", {}))
    # Those of the list whose sources are in target/cargo-home/registry/src.
    steps.append(("realcrates", f"python3 tools/realcrates.py {compiler} -j 4", {}))
    # And with all that they need, as cargo builds them: some faults show only in what stands on other crates.
    steps.append(("trees", f"python3 tools/realcrates.py {compiler} --trees -j 6", {"JOBS": "6"}))
    steps.append(("cargo", f"tests/cargo.sh {compiler}", {}))
    for directory in files("tests/spec_*_err"):
        steps.append((os.path.basename(directory), f"bash {directory}/check.sh {compiler}", {}))
    steps.append(("rejected", only_ok(f"tests/reject.sh {compiler} {rejected}"), {}))
    # Pointers that are thin or fat by instance: no test had what these saw within a few programs. Others for each day.
    seed = int(time.time()) // 86400 * 1000
    for mode in ("-g", "-d"):
        for name, options in [("", ""), ("-O", "-O")]:
            steps.append((f"latefuzz{mode}{name}", f"python3 tools/latefuzz.py {compiler} {mode} --flags={options} -j 4 -n 24 -s {seed}", {}))
    for name, options in [("", ""), ("-O", "-O")]:
        steps.append((f"armfuzz{name}", f"python3 tools/armfuzz.py {compiler} --flags={options} -j 4 -n 24 -s {seed}", {}))
        steps.append((f"tempfuzz{name}", f"python3 tools/tempfuzz.py {compiler} --flags={options} -j 4 -n 24 -s {seed}", {}))
    return steps


def only_ok(command):
    """For scripts that print a line for each file: fails if one does not begin with `ok`, and if there is none at all, as when the script did not begin."""
    return f"out=$({command}); grep -v '^ok' <<< \"$out\" && exit 1; n=$(grep -c '^ok' <<< \"$out\"); echo \"$n ok\"; [ $n != 0 ]"


def run_step(setup, step):
    """(name, passed, seconds, output)"""
    name, command, environment = step
    with setup.cores.some(int(environment.get("JOBS", "4"))) as jobs:
        return run_with(setup, name, command, {**environment, "JOBS": str(jobs)})


def run_with(setup, name, command, environment):
    started, limit = time.time(), LONGER.get(name, STEP_SECONDS)
    file = os.path.abspath(f"target/crashes-{name}")
    try:
        done = setup.shell(command, limit, **{"DERUST_STRICT": file, **environment})
        crashed = check.crashes(file)
        passed, output = done.returncode == 0 and not crashed, crashed + done.stdout
    except subprocess.TimeoutExpired:
        passed, output = False, f"no end after {limit} s"
    # One line that grows, for who looks on: agents read all of it at the end.
    print(f"{name}{'' if passed else ' FAILED'} {time.time() - started:.0f}s, ", end="", flush=True)
    return name, passed, time.time() - started, output


def report(commit, results):
    failures = [r for r in results if not r[1]]
    shown = {}  # what a step said first -> its name
    for name, _, seconds, output in failures:
        lines = [x for x in output.splitlines() if not BORING_LINE.search(x)]
        lines = lines or ["it does not say why; its last lines:", *output.splitlines()[-3:]]
        sign = next((x for x in lines if FAILURE_LINE.search(x)), name)
        if sign in shown:
            print(f"\nFAILED: {name}, begins as {shown[sign]}")
            continue
        shown[sign] = name
        print(f"\nFAILED: {name} ({seconds:.0f} s)")
        print("\n".join("    " + x[:200] for x in lines[:12]))
        print(f"    alone: tools/quick.py {commit} --only {name}")
    return len(failures)


def remove_copy(commit):
    """Removes the directory this runs in, if it is the one that send_and_run made."""
    here = os.getcwd()
    if re.search(rf"/target/check/quick/{commit}-\d+$", here):
        os.chdir("..")
        shutil.rmtree(here)


def remove_dead_copies():
    """Those of runs that were ended before they could remove them: an hour old, and no process works in them."""
    here = os.path.dirname(os.path.realpath(os.getcwd()))
    if not here.endswith("/check/quick"):
        return
    used = set()
    for process in glob.glob("/proc/[0-9]*/cwd"):
        try:
            used.add(os.readlink(process))
        except OSError:
            pass
    for folder in glob.glob(f"{here}/*-*"):
        if re.search(r"/[0-9a-f]{8,}-\d+$", folder) and time.time() - os.path.getmtime(folder) > 3600 and not any((u + "/").startswith(folder + "/") for u in used):
            shutil.rmtree(folder, ignore_errors=True)


def run_there(args):
    open(".begun", "w").close()
    remove_dead_copies()
    try:
        return run_all_steps(args)
    finally:
        remove_copy(args.commit)


def chosen(name, only):
    """ONLY is parts of names with commas between them; nothing means all."""
    return any(part in name for part in only.split(","))


def run_all_steps(args):
    started = time.time()
    setup = Setup(args.commit)
    setup.build()
    print(f"built in {time.time() - started:.0f} s", flush=True)
    setup.make_images()
    print(f"with the images of the real library {time.time() - started:.0f} s", flush=True)
    steps = [s for s in all_steps(setup, args.changed) if chosen(s[0], args.only)]
    if os.uname().nodename != "leaf":
        left_out = [s[0] for s in steps if s[0] in ONLY_LEAF]
        steps = [s for s in steps if s[0] not in ONLY_LEAF]
        if left_out:
            print(f"NOT RUN: {', '.join(left_out)}: their numbers are from leaf. Run them with --on leaf --only NAME", flush=True)
    if not steps:
        sys.exit(f"no step has any of {args.only!r} in its name")
    print(f"{len(steps)} steps, as they end: ", end="", flush=True)
    with concurrent.futures.ThreadPoolExecutor(args.j) as pool:
        results = list(pool.map(lambda s: run_step(setup, s), steps))
    print()
    check.report_not_run([(name, output) for name, _, _, output in results])
    failed = report(args.commit, results)
    print(f"\nquick: {len(steps) - failed} of {len(steps)} steps passed, {time.time() - started:.0f} s")
    return failed != 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("commit", nargs="?", default="HEAD")
    parser.add_argument("--only", default="", help="parts of names of steps, with commas between them")
    parser.add_argument("-j", "--at-once", dest="j", type=int, default=8, help="steps at the same time, each with 4 jobs or more")
    parser.add_argument("--on", choices=("leaf", "simbox"), help="only there; see tools/anywhere.py")
    parser.add_argument("--wait", type=int, metavar="SECONDS", help="so long for that machine, if it does not answer")
    parser.add_argument("--there", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--changed", nargs="*", default=[], help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.there:
        return run_there(args)
    return send_and_run(args.commit, args.only, args.j, args.on, args.wait)


if __name__ == "__main__":
    sys.exit(main())

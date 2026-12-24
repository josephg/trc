#!/usr/bin/env python3
"""What a branch must pass before it goes into a batch, in about three minutes.

    tools/quick.py [COMMIT]                 default: HEAD
    tools/quick.py COMMIT --only real-wasm  only the steps with this in their name

Builds COMMIT on the test machine and runs a sample of the tests there for every kind of target, library
and optimisation. The whole tools/check.sh has failed for branches that were tested in only one of these ways.
The sample is every ninth test, all tests that COMMIT added or changed since main, and the tests of the real library.
All of it is compiled with the real library; our own, which goes away, is only looked after in the steps `own-..`.

All steps run at the same time. For each one that fails, its first lines are shown and how to run it alone.

The copy of the sources there, ~/src/derust/target/check/quick/COMMIT-PROCESS, is removed at the end.
"""
import argparse
import concurrent.futures
import glob
import os
import re
import shlex
import shutil
import subprocess
import sys
import time

HOST = os.environ.get("DERUST_HOST", "leaf")
DIRECTORY = "src/derust/target/check/quick"
LINUX = "x86_64-unknown-linux-gnu"
WASM = "wasm32-wasip1"
SAMPLE = 9
OPTIONS = {"-O": "-O", "-O-asserts": "-O -C debug-assertions=on", "-noopt": "-C opt=-all"}
STEP_SECONDS = 400
CHANGED_TEST = re.compile(r"^tests/(run|core|panic|realstd|reject)[^/]*/[^/]*\.rs$")
OTHER_SYSTEMS = re.compile(r"^tests/run_(freebsd|linux|libc)/")
FAILURE_LINE = re.compile(r"FAIL|BAD|DIFFERENT|error")
BORING_LINE = re.compile(r"^ok\b|: ok$|\b0 bad$")


# ---- on the machine where this is called ----

def git(*arguments):
    return subprocess.run(["git", *arguments], capture_output=True, text=True, check=True).stdout.strip()


def send_and_run(commit, only, at_once):
    """Copies the commit to HOST and calls this script there."""
    os.chdir(git("rev-parse", "--show-toplevel"))
    commit = git("rev-parse", "--short=8", commit + "^{commit}")
    base = git("merge-base", "main", commit)
    changed = git("diff", "--name-only", "--diff-filter=AM", base, commit, "--", "tests").splitlines()
    changed = [f for f in changed if CHANGED_TEST.match(f)]
    place = f"{DIRECTORY}/{commit}-{os.getpid()}"  # the same commit may be tested twice at once
    archive = subprocess.Popen(["git", "archive", commit, "core", "tools", "tests"], stdout=subprocess.PIPE)
    subprocess.run(["ssh", HOST, f"mkdir -p {place} && tar x -m -C {place}"], stdin=archive.stdout, check=True)
    subprocess.run(["scp", "-q", __file__, f"{HOST}:{place}/tools/quick.py"], check=True)  # COMMIT may be older than it
    seconds = "900" if at_once > 1 else "2400"
    call = ["../../../../busy", "timeout", seconds, "python3", "tools/quick.py", "--there", commit, "--only", only]
    call += ["--at-once", str(at_once)]
    call += ["--changed", *changed]
    print(f"{commit} on {HOST}, {len(changed)} changed tests", flush=True)
    return subprocess.run(["ssh", HOST, f"cd {place} && {shlex.join(call)}"]).returncode


# ---- on HOST ----

class Setup:
    """The compiler that is tested, and what the test scripts want to have in their environment."""

    def __init__(self, commit):
        self.root = os.path.expanduser("~/src/derust")
        self.compiler = os.path.abspath("core/target/release/derust")
        self.environment = dict(
            os.environ,
            RUSTUP_AUTO_INSTALL="0",
            CARGO_HOME=f"{self.root}/target/cargo-home",
            TMPDIR=f"{self.root}/target/tmp",
            ORACLE=f"{self.root}/target/oracle",
            DERUST_CACHE=os.path.abspath("target/std"),
            JOBS="4",
            RUSTC_BOOTSTRAP="1",  # many of our tests need a feature
            CARGO_BUILD_JOBS="4",
        )

    def shell(self, command, seconds=STEP_SECONDS, **more):
        environment = dict(self.environment, **more)
        return subprocess.run(["bash", "-c", command], env=environment, timeout=seconds,
                              stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")

    def build(self):
        if not os.path.exists("target/bench"):
            os.makedirs("target", exist_ok=True)
            os.symlink(f"{self.root}/target/bench", "target/bench")
        done = self.shell("cd core && cargo build --release --offline")
        if done.returncode != 0 or "warning: unused" in done.stdout:
            sys.exit(f"{done.stdout[-3000:]}\nBUILD FAILED")

    def make_images(self):
        """Has the images of the real library made before many steps want them: tests may neither write so much nor run so long."""
        targets = self.shell(f"{self.compiler} --print target-list").stdout.split()
        done = self.shell(f"{self.compiler} --make-std {' '.join(targets)}")
        if done.returncode != 0:
            sys.exit(f"{done.stdout[-3000:]}\nTHE IMAGES OF THE REAL LIBRARY FAIL")


def files(*patterns):
    return sorted(f for p in patterns for f in glob.glob(p))


def sample(names, changed, prefix):
    chosen = names[::SAMPLE] + [f for f in changed if f.startswith(prefix)]
    return sorted(set(chosen))


def all_steps(setup, changed):
    """[(name, command, more environment)]"""
    compiler = setup.compiler
    directories = ["tests/run*/*.rs", "tests/core/*.rs", *(f"tests/spec_{x}/*.rs" for x in ("closures", "drop", "macros", "traits"))]
    all_programs = [f for f in files(*directories) if not OTHER_SYSTEMS.match(f)]
    changed_programs = [f for f in changed if not OTHER_SYSTEMS.match(f)]
    programs = shlex.join(sample(all_programs, changed_programs, ("tests/run", "tests/core")))
    rejected = shlex.join(sample(files("tests/reject*/*.rs"), changed, "tests/reject"))
    cut = shlex.join(files("tests/*_chunks/*.rs", "tests/*_privacy/*.rs", "tests/*_lex/*.rs")[::SAMPLE])
    real_programs = shlex.join(files("tests/realstd/*.rs"))
    # A panic ends the program there.
    for_wasm = shlex.join(f for f in files("tests/realstd/*.rs") if not re.search("unwind|poison|weak_math", f))

    steps = []
    for name, options in [("", ""), *OPTIONS.items()]:
        for target, short in [(LINUX, "linux"), (WASM, "wasm")]:
            steps.append((f"{short}{name}", f"tests/target.sh {compiler} {target} {programs}", {"FLAGS": options}))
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
    steps.append(("split", f"python3 tools/split.py {compiler} -j 4 {shlex.join(all_programs)}", {}))
    steps.append(("std-images", f"python3 tests/std_images.py {compiler} killed_alone damaged_below no_room", {}))
    steps.append(("stable", f"python3 tests/stable.py {compiler}", {}))
    steps.append(("names", f"python3 tests/names.py {compiler}", {}))
    steps.append(("wasm-exports", f"bash tests/wasm_exports.sh {compiler}", {}))
    steps.append(("routines", f"tools/routines.sh {compiler} --check", {}))
    steps.append(("crates", f"python3 tests/crates.py tests/crates -j 4 {compiler}", {}))
    # The real library has another crate there, which has to be the same with and without checks.
    steps.append(("crates-wasm", f"python3 tests/crates.py tests/crates -j 4 --target {WASM} {compiler}", {}))
    steps.append(("procmac", f"python3 tests/procmac.py {compiler}", {}))
    # Those of the list whose sources are in target/cargo-home/registry/src.
    steps.append(("realcrates", f"python3 tools/realcrates.py {compiler} -j 4", {}))
    steps.append(("cargo", f"tests/cargo.sh {compiler}", {}))
    for directory in files("tests/spec_*_err"):
        steps.append((os.path.basename(directory), f"bash {directory}/check.sh {compiler}", {}))
    steps.append(("rejected", only_ok(f"tests/reject.sh {compiler} {rejected}"), {}))
    steps.append(("cut", only_ok(f"tests/chunks.sh {compiler} {cut}"), {}))
    # Pointers that are thin or fat by instance: no test had what these saw within a few programs. Others for each day.
    seed = int(time.time()) // 86400 * 1000
    for mode in ("-g", "-d"):
        for name, options in [("", ""), ("-O", "-O")]:
            steps.append((f"latefuzz{mode}{name}", f"python3 tools/latefuzz.py {compiler} {mode} --flags={options} -j 4 -n 24 -s {seed}", {}))
    return steps + own_steps(compiler, programs)


def own_steps(compiler, programs):
    """Until our own library goes away it must not break: the sample once for each kind of target, and all of the library itself."""
    steps = []
    for target, short in [(LINUX, "linux"), (WASM, "wasm")]:
        steps.append((f"own-{short}", f"tests/target.sh {compiler} {target} {programs}", {"FLAGS": "--std own"}))
        steps.append((f"own-core-{short}", own_core_command(compiler, target), {}))
    return steps


def only_ok(command):
    """For scripts that print a line for each file: fails if one does not begin with `ok`."""
    return f"! {command} | grep -v '^ok'"


def own_core_command(compiler, target):
    """The whole of our own core library as one crate, also what no program uses. Written once, by write_own_core."""
    options = f"--std own --target {target} --edition 2024 --crate-type lib --crate-name core"
    return f"{compiler} {options} target/own_core.rs -o target/own_core.{target}"


def write_own_core():
    with open("core/src/main.rs") as f:
        line = next(x for x in f if '"<core>"' in x)
    parts = []
    for name in re.findall(r"lib/[a-z]*\.rs", line):
        with open(f"core/src/{name}") as f:
            text = f.read()
        if name == "lib/pers.rs":
            text = '#[cfg(panic = "unwind")] mod pers_ { use crate::unwind_::imp::*;\n' + text + "}\n"
        parts.append(text)
    with open("target/own_core.rs", "w") as f:
        f.write("".join(parts))


def run_step(setup, step):
    """(name, passed, seconds, output)"""
    name, command, environment = step
    started = time.time()
    try:
        done = setup.shell(command, **environment)
        passed, output = done.returncode == 0, done.stdout
    except subprocess.TimeoutExpired:
        passed, output = False, f"no end after {STEP_SECONDS} s"
    return name, passed, time.time() - started, output


def report(commit, results):
    print("passed:", ", ".join(f"{name} {seconds:.0f}s" for name, passed, seconds, _ in results if passed))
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


def run_there(args):
    try:
        return run_all_steps(args)
    finally:
        remove_copy(args.commit)


def run_all_steps(args):
    started = time.time()
    setup = Setup(args.commit)
    setup.build()
    print(f"built in {time.time() - started:.0f} s", flush=True)
    setup.make_images()
    print(f"with the images of the real library {time.time() - started:.0f} s", flush=True)
    write_own_core()
    steps = [s for s in all_steps(setup, args.changed) if args.only in s[0]]
    if not steps:
        sys.exit(f"no step has {args.only!r} in its name")
    with concurrent.futures.ThreadPoolExecutor(args.at_once) as pool:
        results = list(pool.map(lambda s: run_step(setup, s), steps))
    failed = report(args.commit, results)
    print(f"\nquick: {len(steps) - failed} of {len(steps)} steps passed, {time.time() - started:.0f} s")
    return failed != 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("commit", nargs="?", default="HEAD")
    parser.add_argument("--only", default="", help="part of the name of a step")
    parser.add_argument("--at-once", type=int, default=8, help="how many steps at once (8), each of up to 4 jobs")
    parser.add_argument("--there", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--changed", nargs="*", default=[], help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.there:
        return run_there(args)
    return send_and_run(args.commit, args.only, args.at_once)


if __name__ == "__main__":
    sys.exit(main())

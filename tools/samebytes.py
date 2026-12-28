#!/usr/bin/env python3
"""Do two compilers make the same programs, byte for byte, and say the same of what they reject? For changes that only move or tidy code.

    q test --build OLD=baseline:iter --build NEW=iter -- 'tools/samebytes.py $OLD $NEW'     on leaf, from the tree with the change
    tools/samebytes.py OLD NEW [--every N] [--only PART,..] [-j N] [-v]

    files      each program of tests/ and bench/inputs, right or wrong, with the options and the edition it asks for: for all targets, plain, with -O and with -g,
               and in the other WAYS; those in folders for wrong ones only plain, and for this machine in some of the ways
    suite      each file of rustc's tests/ui, for this machine: most of the messages that there are. What needs other crates is an error on both sides
    projects   the same programs, each as a program and as a library, by the engine: one process for a whole build
    crates     the cases of tests/crates and tests/crates_err: for all targets with a process for each crate, and by the engine
    lints      real crates of the registry (tests/realcrates.txt): what is said of them with all warnings
    edits      small projects and random ones (tests/projects.py, tools/projectfuzz.py) in an engine that stays, after each of some edits
    real       real programs with all that they need (PLANS), plain and with -O: a process for each crate, and by the engine; and one of them after edits

--every N compiles only each Nth, of `real` the smallest program.
It fails if anything differs, if a compiler crashes or has no end, also if both do, and if less was made than LEAST says.
Of libraries only a number is told: their tables are the compiler's own business. For a change that leaves these alone it is 0, and then also the code of
libraries is the same that no program uses.
"""
import argparse
import collections
import concurrent.futures
import contextlib
import glob
import hashlib
import json
import os
import random
import re
import shlex
import shutil
import struct
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path += [f"{ROOT}/tests", f"{ROOT}/tools"]
import both_ways  # noqa: E402
import check  # noqa: E402
import crates  # noqa: E402
import projectfuzz  # noqa: E402
import projects  # noqa: E402
import realcrates  # noqa: E402
import rustversion  # noqa: E402

HOST = "aarch64-apple-darwin" if sys.platform == "darwin" else "x86_64-unknown-linux-gnu"
OPTIONS = [[], ["-O"], ["-g"]]
# For this machine only.
WAYS = [["-O", "-C", "debug-assertions=on"], ["-C", "opt=-all"], ["-O", "-C", "target-cpu=x86-64"], ["-C", "panic=abort"], ["-C", "overflow-checks=off"], ["--no-panic-messages"], ["--test"], ["--warnings"],
        ["--crate-type", "lib"]]
# Builds of real programs, as cargo called the compiler (tools/oneprocess.py writes such files). They are on the machines for tests, with the sources that they name.
PLANS = os.path.expanduser("~/src/derust/target/plans")
SMALL_PLAN, EDITED_PLAN = "ripgrep", "just"
SUITE = os.path.expanduser(f"~/src/derust/target/rustc-tests/{rustversion.VERSION}/tests/ui")  # see tools/rusttests.py
RANDOM = 40  # projects
INPUTS = ["k10", "k100", "n100", "n100l", "r30", "r100", "r100c", "r100cd", "r100f", "r100m", "r100n"]  # large generated programs, of bench/inputs
SECONDS = 120  # for one compilation; and as many of processor time
LIBRARY, HEAD = b"derust 1", 1016  # how one begins, and how long its head is; its last two numbers are a sum and the time
# So many programs, errors and libraries each part has at least without --every: one that has less does not see what it saw once.
LEAST = {"files": (58000, 40900, 3400), "suite": (8100, 13000, 450), "projects": (9100, 8300, 0), "crates": (1750, 1770, 4600), "lints": (0, 0, 500), "edits": (1500, 40, 1400), "real": (4000, 0, 8000)}


# ---- one side ----


def lasting(library):
    """A hash of a library without what depends on the time, or on the build of the compiler alone: its number, and those that libraries know each other by.
    See `Head`, `Info` and `Info::pack` in core/src/image.rs."""
    begin, length = struct.unpack("<QQ", library[48:64])
    info, at, kept = library[begin:begin + length], 0, []

    def number(keep=True):
        nonlocal at
        at += 8
        kept.append(info[at - 8:at] if keep else b"-")
        return int.from_bytes(info[at - 8:at], "little")

    def text():
        nonlocal at
        n = number()
        at += n
        kept.append(info[at - n:at])

    for _ in range(number()):  # the one that it stands on: path and sum
        text()
        kept[-1] = re.sub(rb"derust-std-[0-9a-f]{16}", b"-", kept[-1])
        number(False)
    number()  # one crate
    number(False)
    for _ in ("name", "metadata", "edition", "cfgs"):
        text()
    number()
    for _ in range(number()):  # names of folders that are told as others
        text()
        text()
    for _ in range(number()):  # crates that it uses
        text()
        number(False)
    return hashlib.sha256(b"".join([library[16:40], library[48:HEAD - 16], library[HEAD:begin], *kept, info[at:], library[begin + length:]])).hexdigest()


class Side:
    """What one compiler makes of a job: how each call ended and what it said, and the files."""

    def __init__(self, compiler, folder):
        self.compiler, self.folder = compiler, folder
        self.calls, self.files, self.libraries = [], {}, {}
        self.env = dict(os.environ, RUSTC_BOOTSTRAP="1", DERUST_STRICT="1")
        self.lock = threading.Lock()
        self.by_engine = False

    def call(self, name, words, cwd=None, env=None, program=None):
        """Runs the compiler, or `program`."""
        limited = ["sh", "-c", f'ulimit -t {SECONDS}; exec "$@"', "sh", program or self.compiler, *words]
        try:
            done = subprocess.run(limited, cwd=cwd or self.folder, env={**self.env, **(env or {})}, stdin=subprocess.DEVNULL, capture_output=True, timeout=SECONDS)
            code, said = done.returncode, done.stderr + done.stdout
        except subprocess.TimeoutExpired:
            code, said = "no end", b""
        self.note(name, code, said.decode(errors="replace"))

    def note(self, name, code, said):
        with self.lock:
            self.calls.append((name, code, both_ways.NOISE.sub("", said)))

    def take(self, name, path):
        """Notes what was made there, if there is anything, and removes it."""
        try:
            with open(path, "rb") as f:
                made = f.read()
        except FileNotFoundError:
            return
        os.remove(path)
        if made.startswith(LIBRARY):
            # Which number a type gets in an engine depends on which thread is first.
            if not self.by_engine:
                self.libraries[name] = lasting(made)
        else:
            self.files[name] = hashlib.sha256(made).hexdigest(), len(made)

    def take_all(self, name, folder):
        for path in sorted(Path(folder).rglob("*")):
            if path.is_file() and path.suffix not in (".d", ".rs"):
                self.take(f"{name}{path.relative_to(folder)}", path)

    def look_at(self, name, files):
        """Notes files that stay where they are: the engine does not make again what is still right."""
        copy = f"{self.folder}/copy"
        for file in files:
            if os.path.exists(file):
                shutil.copy(file, copy)
                self.take(f"{name}{os.path.basename(file)}", copy)


# ---- the jobs ----
# Each is a fn that is given a Side with an empty folder, and arguments. Both sides have the same folder, as its name may stand in what they make.


def own_flags(file):
    """The options and the edition that a program asks for."""
    with open(file, encoding="utf8", errors="replace") as f:
        text = f.read()
    flags = re.search(r"(?m)^// flags: *(.*)", "\n".join(text.splitlines()[:4]))
    edition = re.search(r"(?m)^// edition: *(\d+)", text)
    if file.startswith(SUITE):
        edition = re.search(r"(?m)^//@ *edition: *(\d+)", text)
        return [*(w for words in re.findall(r"(?m)^//@ *compile-flags: *(.*)", text) for w in words.split()), "--edition", edition[1] if edition else "2015"]
    checked = ["-C", "debug-assertions=on"] if "/bench/n100" in file else []  # as rustc, they need fns that are there only then
    return (shlex.split(flags[1]) if flags else []) + (["--edition", edition[1]] if edition else []) + checked


def one_file(side, file, options):
    side.call("", [*own_flags(file), *options, "--reproducible", "-j2", file, "-o", f"{side.folder}/program"], cwd=ROOT)
    side.take("", f"{side.folder}/program")


def engine(side, plan, options):
    """Builds a plan in one process."""
    with open(f"{side.folder}/plan", "w") as f:
        f.write(plan)
    side.by_engine = True
    side.call("", ["x.rs", *options], env={"DERUST_WORLD": f"{side.folder}/plan"})


def in_any_order(said):
    """The messages of an engine with many threads, sorted: those of a crate come as soon as it is ready."""
    return "\n\n".join(sorted(x.strip("\n") for x in said.split("\n\n")))


def one_project(side, file, library):
    out = f"{side.folder}/out"
    os.mkdir(out)
    flags = own_flags(file)
    words = [*flags, "--target", HOST, file, "--out-dir", out, *(() if "--crate-name" in flags else ("--crate-name", "tried"))]
    calls = [("P", words)]
    if library:
        with open(f"{side.folder}/empty.rs", "w") as f:
            f.write("fn main() {}\n")
        calls = [("L", [*words, "--crate-type", "lib", "--emit=metadata,link"]), ("P", [f"{side.folder}/empty.rs", "--out-dir", out, "--edition", "2021", "--target", HOST])]
    engine(side, both_ways.plan(calls), ["-j2"])
    side.take_all("", out)


def case_of_crates(side, case, options, in_one):
    """One of tests/crates, with a process for each crate or in one."""
    with open(case) as f:
        parts = crates.parts_of(f.read())
    for name, _, text in parts:
        if name not in ("expected", "env", "gone"):
            path = Path(side.folder, name)
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
    env, lines, number = {}, [], {}
    for name, needs, text in parts:
        if name == "env":
            env.update(line.split("=", 1) for line in text.splitlines())
        elif name == "gone" and not in_one:
            for gone in text.split():
                Path(side.folder, gone).unlink(missing_ok=True)
        elif crates.is_crate(name, needs):
            made, below, more, out = crates.call_of(name, needs)
            words = [name, "--reproducible", *options, *more, *out, *(w for alias, crate in below for w in ("--extern", f"{alias}=lib{crate}.rlib"))]
            if in_one:
                all_below = {n for _, crate in below if crate in number for n in (number[crate], *map(int, lines[number[crate]][1].split()))}
                number[made] = len(lines)
                lines.append(["P" if name == "main.rs" else "L", " ".join(map(str, sorted(all_below))), f"\x1d{side.folder}", *(f"\x1e{k}={v}" for k, v in env.items()), *words])
            else:
                side.call(name, [*words, "-j2"], env=env)
    if in_one:
        engine(side, "".join("\x1f".join(line) + "\n" for line in lines), ["-j2"])
    for name in ["main", *(x.name for x in Path(side.folder).glob("lib*.rlib"))]:
        side.take(name, f"{side.folder}/{name}")


def lints(side, crate, options):
    words, root, env = realcrates.setup(realcrates.where(crate))
    side.call("", [*words, "--warnings", "--cap-lints=warn", "--reproducible", *options, "-j2", root, "-o", f"{side.folder}/x.rlib"], env=env)
    side.take("", f"{side.folder}/x.rlib")


@contextlib.contextmanager
def staying(side, plan):
    """An engine that stays. Gives a fn that has it build and notes how that ended."""
    with open(f"{side.folder}/plan", "w") as f:
        f.write(plan)
    env = {**side.env, "DERUST_WORLD": f"{side.folder}/plan", "DERUST_STAY": "1"}
    told, side.by_engine = f"{side.folder}/told", True
    with open(told, "a") as messages, subprocess.Popen([side.compiler, "x.rs", "-j8"], cwd=side.folder, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=messages, text=True) as process:
        clock = threading.Timer(SECONDS, process.kill)
        clock.start()
        builds = []

        def build(name):
            if builds:
                time.sleep(0.05)  # a file that was changed just before it was read is read again
                with contextlib.suppress(BrokenPipeError):
                    process.stdin.write("build\n")
                    process.stdin.flush()
            builds.append(name)
            answer = process.stdout.readline().split()
            with open(told, errors="replace") as f:
                text = f.read()
            os.truncate(told, 0)
            side.note(name, int(answer[1]) if answer[:1] == ["built"] else f"no answer, exit {process.wait()}", in_any_order(text))

        yield build
        with contextlib.suppress(BrokenPipeError):
            process.stdin.close()
        process.wait()
        clock.cancel()


def small_project(side, name):
    """One of tests/projects.py, and its edit."""
    at = Path(side.folder)
    if not all(projects.c_library(*x, at) for x in projects.C.get(name, [])):
        raise FileNotFoundError("a C compiler")
    projects.write_files(name, at)
    plan = projects.plan(projects.PROJECTS[name], at)
    programs = [f"{side.folder}/{c[0]}-{c[0]}" for c in projects.PROJECTS[name] if c[1] == "bin"]
    with staying(side, plan) as build:
        build("first")
        side.look_at("first ", programs)
        if name in projects.EDITS:
            crate, old, new, _ = projects.EDITS[name]
            file = at / (crate if "." in crate else f"{crate}.rs")
            file.write_text(file.read_text().replace(old, new))
            build("edited")
            side.look_at("edited ", programs)


def random_project(side, seed):
    """One of tools/projectfuzz.py: with a process for each call, then in an engine that stays, with edits and one that does not compile."""
    project = projectfuzz.Project(seed)
    project.write(Path(side.folder))
    out = project.folder("alone")
    for c in project.calls:
        words = [project.filled(w, out) for w in c.words]
        env = {n: project.filled(v, out) for n, v in c.environment.items()}
        side.call(c.name, *((words[1:], None, env, words[0]) if c.kind == "R" else ([*words, "--reproducible"], None, env)))
    side.take_all("alone ", out)
    out = project.folder("one")
    chance, programs = random.Random(seed), [f"{out}/{name}-{name}" for name in project.programs()]
    with staying(side, project.plan(out)) as build:
        build("first")
        side.look_at("first ", programs)
        for n in range(3):
            projectfuzz.edit(project, chance)
            build(f"edit {n}")
            side.look_at(f"edit {n} ", programs)
        wrong_and_right(side, build, f"{side.folder}/src/p0.rs")
        side.look_at("mended ", programs)


def wrong_and_right(side, build, file):
    """An edit that does not compile, and then it is taken back."""
    with open(file) as f:
        text = f.read()
    for name, more in [("wrong", '\nconst _WRONG: u8 = "no";\n'), ("mended", "")]:
        with open(file, "w") as f:
            f.write(text + more)
        build(f"{name} {os.path.relpath(file, side.folder)}")


# ---- real programs ----


class Plan:
    """A build by cargo: each line is a call, with its directory and environment."""

    def __init__(self, name, options, out):
        with open(f"{PLANS}/{name}.plan") as f:
            lines = [line.split("\x1f") for line in f.read().replace("@OUT@", out).split("\n") if line]
        self.lines = [line if line[0] == "R" else [*line, *options] for line in lines]

    def text(self):
        return "".join("\x1f".join(line) + "\n" for line in self.lines)

    def calls(self):
        """[(kind, numbers of what it needs, words, environment, directory)], with all folders that they write to."""
        result = []
        for kind, needs, *rest in self.lines:
            words = [w for w in rest if w[:1] not in ("\x1d", "\x1e")]
            env = dict(w[1:].split("=", 1) for w in rest if w.startswith("\x1e"))
            for folder in [env.get("OUT_DIR"), *(words[i + 1] for i, w in enumerate(words) if w == "--out-dir")]:
                if folder:
                    os.makedirs(folder, exist_ok=True)
            result.append((kind, [int(n) for n in needs.split()], words, env, next(w[1:] for w in rest if w.startswith("\x1d"))))
        return result


def crate_by_crate(side, name, options, jobs):
    """A real program with a process for each call."""
    out = f"{side.folder}/out"
    waiting, running, done = dict(enumerate(Plan(name, options, out).calls())), {}, set()
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        while waiting or running:
            for i, (kind, needs, words, env, cwd) in list(waiting.items()):
                if done.issuperset(needs):
                    del waiting[i]
                    what = f"{i} {env.get('CARGO_PKG_NAME', '')}"
                    running[pool.submit(side.call, what, *((words[1:], cwd, env, words[0]) if kind == "R" else ([*words, "--reproducible", "-j2"], cwd, env)))] = i
            ended, _ = concurrent.futures.wait(running, return_when=concurrent.futures.FIRST_COMPLETED)
            done |= {running.pop(x) for x in ended}
    side.take_all("", out)


def by_the_engine(side, name, options, jobs):
    plan = Plan(name, options, f"{side.folder}/out")
    plan.calls()
    engine(side, plan.text(), [f"-j{min(jobs, 8)}"])
    side.calls = [(name, code, in_any_order(said)) for name, code, said in side.calls]
    side.take_all("", f"{side.folder}/out")


def real_edits(side, name):
    """Copies of some crates of a real program are edited: lines move, there is a new fn, and an error that is taken back."""
    out = f"{side.folder}/out"
    plan = Plan(name, [], out)
    roots = {}
    for kind, _, words, env, _ in plan.calls():
        folder, root = env.get("CARGO_MANIFEST_DIR"), next((w for w in words if w.endswith(".rs")), "")
        if kind == "L" and folder and root.startswith(folder + "/"):
            roots[folder] = root
    files = []
    for i, folder in enumerate(sorted(roots)[:: max(1, len(roots) // 6)]):
        copy = f"{side.folder}/copy{i}"
        shutil.copytree(folder, copy)
        plan.lines = [[re.sub(re.escape(folder) + r"(?=/|$)", copy, word) for word in line] for line in plan.lines]
        files.append(roots[folder].replace(folder, copy))

    def programs():
        return [str(x) for x in sorted(Path(out).rglob("*")) if x.is_file() and x.suffix not in (".d", ".rlib", ".rmeta", ".rs")]

    with staying(side, plan.text()) as build:
        build("first")
        side.look_at("first ", programs())
        for file in files:
            for change, more in [("lines", "\n\n"), ("fn", "pub fn samebytes_more(x: u32) -> u32 { x + 7 }\n")]:
                with open(file) as f:
                    text = f.read()
                with open(file, "w") as f:
                    f.write("// A line more.\n" + text if change == "lines" else text + more)
                what = f"{change} in {os.path.relpath(file, side.folder)}"
                build(what)
                side.look_at(what + ": ", programs())
        wrong_and_right(side, build, files[0])
        side.look_at("mended ", programs())


# ---- both sides ----


def differences(a, b):
    """What is wrong with two sides, a line for each."""
    for side, x in (("OLD", a), ("NEW", b)):
        for what, code, said in x.calls:
            if code not in (0, 1):
                yield f"{what} CRASH of {side}, {code}: {said[-400:]}"
    if [x[0] for x in a.calls] != [x[0] for x in b.calls]:
        yield f"{len(b.calls)} calls, not the {len(a.calls)}"
        return
    for (what, code, said), (_, code2, said2) in zip(a.calls, b.calls):
        if code != code2:
            yield f"{what} ends with {code2}, not {code}: {(said2 if code2 else said)[:400]}"
        elif said != said2:
            at = max(next((i for i, (x, y) in enumerate(zip(said, said2)) if x != y), min(len(said), len(said2))) - 60, 0)
            yield f"{what} says {said2[at:at + 160]!r}, not {said[at:at + 160]!r}"
    for file in sorted(a.files.keys() | b.files.keys()):
        if a.files.get(file) != b.files.get(file):
            old, new = (f"{x.files[file][1]} bytes" if file in x.files else "nothing" for x in (a, b))
            yield f"{file} OTHER PROGRAM: {new}, it was {old}"
    if a.libraries.keys() != b.libraries.keys():
        yield f"other libraries: {sorted(a.libraries.keys() ^ b.libraries.keys())[:4]}"


def side_of(compiler, folder, work, arguments):
    shutil.rmtree(folder)
    os.mkdir(folder)
    side = Side(compiler, folder)
    work(side, *arguments)
    side.calls.sort(key=lambda x: x[0])
    return side


def compare(job):
    """(part, files made, errors told, libraries, [those that are not the same], [what is wrong])"""
    (compilers, base), part, work, arguments = job
    name = " ".join(" ".join(x) if isinstance(x, list) else str(x) for x in (work.__name__, *arguments) if x != [])
    folder = tempfile.mkdtemp(dir=base)
    try:
        sides = [side_of(compiler, folder, work, arguments) for compiler in compilers]
        wrong = list(differences(*sides))
    finally:
        shutil.rmtree(folder, ignore_errors=True)
    first, second = (side.libraries for side in sides)
    others = [f"{name}: {x}" for x in first if first[x] != second.get(x)]
    return part, len(sides[0].files), sum(code == 1 for _, code, _ in sides[0].calls), len(first), others, [f"{name}: {x}" for x in wrong]


def differs_alone(job):
    """Does one compiler alone do another thing the second time?"""
    return bool(compare(job)[-1])


def unsteady(pool, jobs):
    """{id of a job: how often OLD alone and NEW alone did not do the same twice, of how many times}, for those where that happened. Then a difference says
    nothing of the change. It is a fault, too, but another one. Most such cases are races, and need a machine that is as busy as it was: so all are repeated at once."""
    times = {id(job): 3 if job[1] == "real" else max(100, min(800, 6400 // len(jobs))) for job in jobs}
    again = [((((compiler, compiler), job[0][1]), *job[1:]), (id(job), who)) for job in jobs for who, compiler in enumerate(job[0][0]) for _ in range(times[id(job)])]
    random.Random(1).shuffle(again)
    found = collections.Counter(what for (_, what), differs in zip(again, pool.map(differs_alone, [job for job, _ in again], chunksize=2)) if differs)
    return {job: (found[job, 0], found[job, 1], n) for job, n in times.items() if found[job, 0] or found[job, 1]}


def sampled(jobs, every):
    """Each Nth, in an order that has nothing to do with names or options, but is always the same."""
    if every == 1:
        return jobs
    return sorted(jobs, key=lambda job: hashlib.md5(json.dumps([job[0].__name__, job[1]]).encode()).digest())[: max(1, len(jobs) // every)]


def small_jobs(targets):
    """{part: [(fn, arguments)]}"""
    files = sorted(glob.glob("tests/*/*.rs") + glob.glob("tests/*/*/main.rs") + [f"target/bench/{x}.rs" for x in INPUTS])
    files = [f for f in files if not f.startswith(("tests/crates", "tests/bigtree", "tests/creep"))]
    ways = [["--target", target, *options] for target in targets for options in OPTIONS] + WAYS
    # What is wrong is so for every target, and seldom depends on an option.
    wrong, ways_of_wrong = re.compile("/reject|_err/|/all_errors/"), [["--target", target] for target in targets] + [["--target", HOST, *options] for options in OPTIONS] + WAYS[-2:]
    # Neither is n100 for wasm: it has fns for `unix` alone.
    cases = sorted(glob.glob("tests/crates/*.rs") + glob.glob("tests/crates_err/*.rs"))
    with open("tests/realcrates.txt") as f:
        real = ["-".join(line.split()[:2]) for line in f if line.strip() and line[0] != "#"]
    real = [crate for crate in real if realcrates.where(crate) and realcrates.setup(realcrates.where(crate))]
    return {
        "files": [(one_file, (file, way)) for way in ways for file in files if (not wrong.search(file) or way in ways_of_wrong) and not ("/n100" in file and any("wasm" in x for x in way))],
        "suite": [(one_file, (file, [])) for file in sorted(glob.glob(f"{SUITE}/**/*.rs", recursive=True))],
        "projects": [(one_project, (file, library)) for library in (False, True) for file in files],
        "crates": [(case_of_crates, (case, ["--target", target, *options], False)) for target in targets for options in OPTIONS for case in cases]
        + [(case_of_crates, (case, options, True)) for options in OPTIONS for case in cases],
        "lints": [(lints, (crate, options)) for options in ([], ["-O"]) for crate in real],
        "edits": [(small_project, (name,)) for name in projects.PROJECTS] + [(random_project, (seed,)) for seed in range(1, RANDOM + 1)],
    }


def real_jobs(every, jobs):
    names = sorted(os.path.basename(x).removesuffix(".plan") for x in glob.glob(f"{PLANS}/*.plan"))
    if every > 1:
        return [(work, (SMALL_PLAN, [], jobs)) for work in (crate_by_crate, by_the_engine) if SMALL_PLAN in names]
    found = [(work, (name, options, jobs)) for name in names for options in ([], ["-O"]) for work in (crate_by_crate, by_the_engine)]
    return found + [(real_edits, (EDITED_PLAN,))] * (EDITED_PLAN in names)


def make_images(compiler, folder, targets):
    """Has the images of the library made, in `folder`."""
    # With one thread: several number the types and fns of the library in the order in which they come, and with them every library that stands on it is another one.
    env = dict(os.environ, DERUST_CACHE=folder, STD_THREADS="1")
    subprocess.run([compiler, "--make-std", *targets], check=True, stderr=subprocess.DEVNULL, env=env)


def tell_progress(done, of, part):
    """For the page of the queue."""
    if done * 50 // of != (done - 1) * 50 // of and "Q_PROGRESS" in os.environ:
        with open(os.environ["Q_PROGRESS"], "a") as f:
            f.write(f"{done}/{of} {part}\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("old", type=os.path.abspath)
    parser.add_argument("new", type=os.path.abspath)
    parser.add_argument("-j", type=int, default=int(os.environ.get("CORES") or os.environ.get("JOBS") or 5))
    parser.add_argument("--every", type=int, default=1, metavar="N")
    parser.add_argument("--only", default="", help="parts, with commas between them")
    parser.add_argument("-v", action="store_true", help="all differences, not 40")
    args = parser.parse_args()
    os.chdir(ROOT)
    check.unpack_inputs(INPUTS)
    started = time.time()
    targets = subprocess.run([args.new, "--print", "target-list"], capture_output=True, text=True, check=True).stdout.split()
    found = collections.defaultdict(lambda: [0] * 6)
    wrong, tables = [], []  # (job, what is wrong); libraries that are not the same
    with tempfile.TemporaryDirectory(prefix="samebytes") as base, concurrent.futures.ProcessPoolExecutor(args.j) as pool, concurrent.futures.ProcessPoolExecutor(max(1, args.j // 4)) as few:
        compilers = args.old, args.new
        # Both in one folder, as its name stands in libraries, too; each compiler finds its own.
        os.environ["DERUST_CACHE"] = f"{base}/std"
        with concurrent.futures.ThreadPoolExecutor() as both_at_once:
            list(both_at_once.map(lambda x: make_images(x, f"{base}/std", targets), dict.fromkeys(compilers)))
        both = compilers, base
        wanted = [x for x in args.only.split(",") if x]
        jobs = [(both, part, *x) for part, all_jobs in small_jobs(targets).items() if not wanted or part in wanted for x in sampled(all_jobs, args.every)]
        # Each of these has processes of its own.
        at_once = max(1, args.j // 4)
        real = [(both, "real", *x) for x in real_jobs(args.every, max(4, args.j // at_once))] if not wanted or "real" in wanted else []
        print(f"{len(jobs) + len(real)} jobs, begin after {time.time() - started:.0f} s", flush=True)
        clock = collections.Counter()
        for some, source in ((jobs, pool.map(compare, jobs, chunksize=8)), (real, few.map(compare, real))):
            for job, (part, files, errors, libraries, others, bad) in zip(some, source):
                tell_progress(sum(x[0] for x in found.values()) + 1, len(jobs) + len(real), part)
                for i, n in enumerate((1, files, errors, libraries, len(others), len(bad))):
                    found[part][i] += n
                clock[part] = time.time() - started
                wrong += [(job, x) for x in bad]
                tables += others
        suspects = {id(job): job for job, _ in wrong}
        # If there are many, it is the change.
        alone = unsteady(pool, list(suspects.values())) if 0 < len(suspects) <= 40 else {}
        said = {job: f"UNSTEADY, alone OLD differs from itself {old} times of {n}, NEW {new}: " for job, (old, new, n) in alone.items()}
        wrong = [said.get(id(job), "") + x for job, x in wrong]
    print("\n".join(x.replace("\n", " ") for x in (wrong if args.v else wrong[:40])))
    for x in tables if args.v else tables[:4]:
        print(f"not the same library: {x}")
    differ = len(wrong)
    for part, (count, files, errors, libraries, others, bad) in found.items():
        print(f"{part}: {files} programs and {errors} errors of {count} jobs compared, {bad} differences, done after {clock[part]:.0f} s; {others} of {libraries} libraries are not the same")
        if args.every == 1 and any(x < y for x, y in zip((files, errors, libraries), LEAST[part])):
            wrong.append(part)
            print(f"TOO FEW: {part} has had {LEAST[part]} programs, errors and libraries")
    total = [sum(x[i] for x in found.values()) for i in (1, 2)]
    if not total[0]:
        wrong.append("nothing")
        print("TOO FEW: no program was made")
    print(f"samebytes: {total[0]} programs and {total[1]} errors compared, {differ} differences, {time.time() - started:.0f} s: {'FAILED' if wrong else 'the same'}")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())

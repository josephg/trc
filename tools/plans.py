#!/usr/bin/env python3
"""Does core/plan plan the same calls of the compiler as cargo makes?

    tools/plans.py COMPILER [NAME..]     projects of $PLANS/apps and $PLANS/repos (designs/build/prepare.py puts them there), or these: apps/bat
        --modes build,check,build-O,check-O    which commands (all four)
        --shard I/N   only each Nth project, from the Ith on (0/1)
        --keep        leaves the folder of each project: notes of cargo's calls, and the plan
        -v            all differences, not only the first ones
        --command     also `COMPILER build` and the like, which must build what cargo builds with COMPILER; of tests/apps.txt the programs must print the same

Cargo builds each project with a wrapper in the compiler's place that notes each call and what each build script prints. COMPILER compiles, as it is
quick; if it cannot, rustc does. Then the planner gets what the scripts printed, and its calls have to be the same: arguments in the same order, but for
`--extern` and `-L dependency=`; variables; folders. The hashes in names are our own. So each hash is replaced by a digest of the call that it stands for, on both sides:
two calls are the same only if all that they need are, too. Where cargo cannot build a project here, as for want of a library of the system, the calls that it has made
must be in the plan: `part`.

Not compared, on purpose: how cargo wants its messages, its `--force-warn=unused_crate_dependencies`, where shared libraries and certificates
are looked for, and the paths of cargo and rustdoc. Sources of others are built, so all runs without network and may write only in its folder."""
import argparse
import collections
import concurrent.futures
import glob
import hashlib
import os
import re
import shutil
import subprocess
import sys

import cratetests
import oneprocess

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PLANS = os.environ.get("PLANS", "/scratch/derust/build-plan")
HOME = f"{PLANS}/cargo-home"
JOBS = "4"
SECONDS = 1800
MODES = {"build": ["build"], "check": ["check"], "build-O": ["build", "--release"], "check-O": ["check", "--release"]}
# With --release the noted words are those of cargo, but nobody needs the machine code to be good.
WRAPPER = f"""#!/bin/bash
case " $* " in *" -vV "*) exec rustc "$@";; esac
if [ "$REAL" = rustc ]; then rustc "$@"; else
    words=()
    for word in "$@"; do
        case "$word" in opt-level=*) word=opt-level=0;; lto*) word=lto=off;; esac
        words+=("$word")
    done
    "$REAL" "${{words[@]}}"
fi
code=$?
{oneprocess.NOTES}exit $code
"""
HASH = re.compile(r"(?<=[-/])[0-9a-f]{16}(?![0-9a-zA-Z_])")
MESSAGES = ("--json", "--error-format", "--diagnostic-width", "--force-warn=unused_crate_dependencies")
NOT_COMPARED = {"LD_LIBRARY_PATH", "CARGO", "CARGO_MAKEFLAGS", "MAKEFLAGS", "MFLAGS", "RUSTDOC", "SSL_CERT_DIR", "SSL_CERT_FILE", *oneprocess.NOT_ITS}
ANY_ORDER = ("--extern", "-L dependency=")  # cargo sorts the second by the hashes in them
WITH_VALUE = {"-C", "-L", "-l", "--cfg", "--check-cfg", "--extern", "--crate-type", "--cap-lints", "--out-dir", "--target", "--crate-name"}


class Failed(Exception):
    pass


class Call:
    def __init__(self, runs, words, variables, folder):
        self.runs, self.folder, self.out = runs, folder, variables.get("OUT_DIR")
        self.words = [] if runs else [word for word in words if not word.startswith(MESSAGES)]
        self.variables = {name: re.sub(r"[\r\n]", " ", value) for name, value in variables.items() if name not in NOT_COMPARED}
        # Each has a folder of its own, build/NAME/HASH/out.
        out = self.out if runs else words[words.index("--out-dir") + 1]
        self.hash = os.path.basename(os.path.dirname(out))
        self.title = f"{variables.get('CARGO_PKG_NAME')} {variables.get('CARGO_PKG_VERSION')} " + ("(runs its script)" if runs else words[words.index("--crate-name") + 1])

    def key(self):
        """What tells one run of a script from the others of its package, without what other scripts have said."""
        names = ("CARGO_PKG_NAME", "CARGO_PKG_VERSION", "OPT_LEVEL", "DEBUG", "TARGET", "PROFILE")
        return tuple(sorted(x for x in self.variables.items() if x[0] in names or x[0].startswith(("CARGO_FEATURE_", "CARGO_CFG_"))))

    def lines(self, rename):
        """Each thing that is compared, with hashes renamed."""
        words, externs, i = [], [], 0
        while i < len(self.words):
            size = 2 if self.words[i] in WITH_VALUE else 1
            text = " ".join(self.words[i : i + size])
            i += size
            if not text.startswith("-C metadata="):
                (externs if text.startswith(ANY_ORDER) else words).append(text)
        variables = [f"{name}={value}" for name, value in sorted(self.variables.items())]
        return [rename(line) for line in [*words, *externs, *variables, f"in {self.folder}"]]


def named(calls):
    """{digest: [(call, its lines)]}"""
    by_hash = {call.hash: call for call in calls if call.hash}
    digests, found = {}, {}

    def digest(call):
        if id(call) not in digests:
            digests[id(call)] = "itself"
            lines = call.lines(rename)
            text = "\n".join([line for line in lines if not line.startswith(ANY_ORDER)] + sorted(line for line in lines if line.startswith(ANY_ORDER)))
            digests[id(call)] = hashlib.sha256(text.encode()).hexdigest()[:12]
            found.setdefault(digests[id(call)], []).append((call, lines))
        return digests[id(call)]

    def rename(text):
        return HASH.sub(lambda match: f"<{digest(by_hash[match[0]])}>" if match[0] in by_hash else match[0], text)

    for call in calls:
        digest(call)
    return found


def noted(folder, outer):
    calls = []
    for name in sorted(os.listdir(folder)):
        with open(f"{folder}/{name}", errors="replace") as f:
            kind, directory, count, *rest = f.read().rstrip("\0").split("\0")
        pairs = (pair.partition("=")[::2] for pair in rest[int(count) :])
        variables = {name: value for name, value in pairs if name == "RUSTC" and kind == "R" or outer.get(name) != value and not name.startswith("DERUST")}
        calls.append(Call(kind == "R", rest[: int(count)], variables, directory))
    return calls


def planned(text):
    calls = []
    for line in text.strip("\n").split("\n"):  # splitlines() would also split at 0x1c to 0x1e
        kind, _, *rest = line.split("\x1f")
        pairs = [word[1:].replace("\x1b", "\x1f").partition("=")[::2] for word in rest if word.startswith("\x1e")]
        folder = next(word[1:] for word in rest if word.startswith("\x1d"))
        calls.append(Call(kind == "R", [word for word in rest if word[:1] not in ("\x1c", "\x1d", "\x1e")], dict(pairs), folder))
    return calls


class Project:
    def __init__(self, name, mode, args):
        self.mode, self.compiler, self.planner = mode, args.compiler, args.planner
        self.sources = f"{PLANS}/{name}"
        self.folder = f"{PLANS}/work/{name.replace('/', '-')}-{mode}"
        self.target, self.wrapper = f"{self.folder}/target", f"{self.folder}/wrapper"

    def environment(self, real):
        return {"PATH": f"{cratetests.toolchain()}/bin:/usr/bin:/bin", "HOME": f"{self.folder}/tmp", "TMPDIR": f"{self.folder}/tmp", "CARGO_HOME": HOME, "RUSTC": self.wrapper,
                "DERUST_CACHE": cratetests.CACHE, "DERUST_CALLS": f"{self.folder}/calls", "REAL": real, "LANG": "C.UTF-8"}

    def run(self, command, real):
        readable = [cratetests.CACHE, os.path.dirname(self.compiler)]
        return subprocess.run(cratetests.sandboxed(command, self.folder, readable), cwd=self.sources, env=self.environment(real), stdin=subprocess.DEVNULL,
                              capture_output=True, text=True, errors="replace", timeout=SECONDS)

    def of_cargo(self):
        """The calls that cargo made, and who compiled."""
        for real in (self.compiler, "rustc"):
            shutil.rmtree(self.folder, ignore_errors=True)
            for name in ("tmp", "calls", "told"):
                os.makedirs(f"{self.folder}/{name}")
            with open(self.wrapper, "w") as f:
                f.write(WRAPPER)
            os.chmod(self.wrapper, 0o755)
            done = self.run(["cargo", *MODES[self.mode], "--locked", "--offline", "-j", JOBS, "--target-dir", self.target], real)
            self.real, self.is_whole = real, done.returncode == 0  # the planner has to hear the same answers
            if done.returncode == 0:
                return noted(f"{self.folder}/calls", self.environment(real)), real
        errors = [line for line in done.stderr.splitlines() if line.startswith("error")]
        calls = noted(f"{self.folder}/calls", self.environment(real))
        if not calls:
            raise Failed("cargo cannot build it: " + (errors or [done.stderr[-200:]])[0])
        return calls, f"rustc, in part: {(errors or [''])[0][:150]}"

    def plan(self, *more):
        done = self.run([self.planner, "--compiler", self.wrapper, *more, *MODES[self.mode], "-j", JOBS, "--target-dir", self.target], self.real)
        if done.returncode != 0:
            raise Failed(f"no plan: {done.stderr.strip()[-400:]}")
        with open(f"{self.folder}/plan", "w") as f:
            f.write(done.stdout)
        return planned(done.stdout)

    def compare(self):
        """(calls compared, differences, a note)"""
        theirs, real = self.of_cargo()
        runs = {}
        for call in theirs:
            if call.runs:
                runs.setdefault(call.key(), []).append(call)
        pairs = [(i, call, runs[call.key()][0]) for i, call in enumerate(self.plan()) if call.runs and call.key() in runs]
        # What a script printed names its own folder and those of others.
        folders = {their.out: call.out for _, call, their in pairs}
        for i, _, their in pairs:
            with open(f"{os.path.dirname(their.out)}/run/stdout", errors="replace") as f:
                text = f.read()
            for old, new in folders.items():
                text = text.replace(old, new)
            with open(f"{self.folder}/told/{i}", "w") as f:
                f.write(text)
        ours = self.plan("--told", f"{self.folder}/told")
        found = differences(named(theirs), named(ours))
        if not self.is_whole:
            found = [x for x in found if x[1] != [ONLY_PLAN]]
        return len(theirs), found, "" if real == self.compiler else f" (compiled by {real})"

    def built(self, commands):
        """What is wrong with `COMPILER build`, after `compare`: lines."""
        if self.real != self.compiler:
            return None
        done = self.run([self.compiler, *MODES[self.mode], "--locked", "--offline", "-j", JOBS, "--target-dir", f"{self.folder}/ours"], self.compiler)
        if done.returncode != 0:
            errors = [line for line in done.stderr.splitlines() if re.match(r"error|project:|thread", line)]
            return [f"the command fails: {line}" for line in errors[:4] or [done.stderr[-300:]]]
        wrong = []
        profile = "release" if "--release" in MODES[self.mode] else "debug"
        for command in commands if MODES[self.mode][0] == "build" else ():
            said = []
            # That of cargo twice: what is not the same then says nothing.
            for folder in (f"{self.target}/{profile}", f"{self.target}/{profile}", f"{self.folder}/ours/derust/{profile}"):
                env = {**self.environment("rustc"), "PATH": f"{folder}:/usr/bin:/bin", "TERM": "dumb"}
                ran = subprocess.run(cratetests.sandboxed(["bash", "-c", command], self.folder), cwd=self.sources, env=env, stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace", timeout=120)
                said.append((ran.returncode, ran.stdout))
            if said[0] == said[1] != said[2]:
                wrong.append(f"other output of `{command}`: {said[0][0]} {said[0][1][-150:]!r}, and with the command {said[2][0]} {said[2][1][-150:]!r}")
        return wrong


def differences(theirs, ours):
    """What is on one side only: [(title, lines)]. Of two calls for the same crate only the lines that differ."""
    left = {side: collections.defaultdict(list) for side in "-+"}
    for side, mine, other in (("-", theirs, ours), ("+", ours, theirs)):
        for digest, calls in mine.items():
            for call, lines in calls[len(other.get(digest, [])) :]:
                left[side][call.title].append([re.sub(r"<\w+>", "<>", line) for line in lines])
    found = []
    for title in sorted({*left["-"], *left["+"]}):
        old, new = left["-"][title], left["+"][title]
        while old and new:
            lines = old.pop(0)
            best = min(new, key=lambda other: len(set(other) ^ set(lines)))  # the one that is most like it
            new.remove(best)
            a, b = collections.Counter(lines), collections.Counter(best)
            own = [f"- {line}" for line in a - b] + [f"+ {line}" for line in b - a]
            in_order = [[line for line in x if not line.startswith(ANY_ORDER)] for x in (lines, best)]
            found.append((title, own or [LATER if in_order[0] == in_order[1] else "the same words in another order"]))
        found += [(title, ["only cargo has it"])] * len(old) + [(title, [ONLY_PLAN])] * len(new)
    return found


ONLY_PLAN = "only the plan has it"
LATER = "only what it needs differs"


def one(name, mode, args):
    project = Project(name, mode, args)
    try:
        count, found, note = project.compare()
        if args.command:
            wrong = project.built(COMMANDS.get(name, []))
            note += " (command not tried)" if wrong is None else "" if wrong else " and the command"
            found += [("the command", [line]) for line in wrong or []]
    except (Failed, subprocess.TimeoutExpired) as problem:
        return name, mode, None, str(problem)[:600], ""
    finally:
        if not args.keep:
            shutil.rmtree(project.folder, ignore_errors=True)
    return name, mode, count, found, note


def commands_of_apps():
    """{apps/NAME: its commands}"""
    with open(f"{ROOT}/tests/apps.txt") as f:
        lines = [line.strip().split(" $ ") for line in f if not line.startswith("#")]
    return {f"apps/{first.split()[0]}": commands for first, *commands in lines}


COMMANDS = commands_of_apps()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("compiler")
    parser.add_argument("names", nargs="*")
    parser.add_argument("--modes", default=",".join(MODES))
    parser.add_argument("--shard", default="0/1")
    parser.add_argument("--keep", action="store_true")
    parser.add_argument("--command", action="store_true")
    parser.add_argument("-v", action="store_true")
    args = parser.parse_args()
    args.compiler = os.path.abspath(args.compiler)
    subprocess.run(["cargo", "build", "--release", "--locked", "-p", "derust-plan"], cwd=f"{ROOT}/core", check=True)
    args.planner = f"{PLANS}/planner-{os.getpid()}"
    shutil.copy(f"{ROOT}/core/target/release/derust-plan", args.planner)  # where the sandbox shows it
    oneprocess.make_images(args.compiler, f"{PLANS}/images")  # nobody can write them in the sandbox
    names = args.names or sorted("/".join(path.split("/")[-2:]) for part in ("apps", "repos") for path in glob.glob(f"{PLANS}/{part}/*"))
    first, step = map(int, args.shard.split("/"))
    todo = [(name, mode) for name in names[first::step] for mode in args.modes.split(",")]
    same = other = calls = missing = 0
    with concurrent.futures.ThreadPoolExecutor(max(1, int(os.environ.get("CORES", 8)) // int(JOBS))) as pool:
        for name, mode, count, found, note in pool.map(lambda x: one(*x, args), todo):
            if count is None:
                missing += 1
                print(f"NOT COMPARED {name} {mode}: {found}", flush=True)
                continue
            calls, same, other = calls + count, same + (not found), other + bool(found)
            print(f"{'differs' if found else 'same'} {name} {mode}: {count} calls{note}" + (f", {len(found)} differ" if found else ""), flush=True)
            found.sort(key=lambda x: x[1] == [LATER])  # what only follows from another difference is told last
            for title, lines in found if args.v else found[:4]:
                print(f"    {title}")
                for line in lines if args.v else lines[:8]:
                    print(f"        {line[:400]}")
    os.remove(args.planner)
    print(f"{same} the same, {other} differ, {missing} not compared; {calls} calls")
    sys.exit(bool(other or missing))


main()

#!/usr/bin/env python3
"""Which crates take terribly long to compile? A crate far above the others is a bug: something in derust grows faster than the program.

    tools/slowcrates.py run COMPILER [NAME..]   compiles the programs of tests/apps.txt and tests/bigtree, or these, with all
                                                that they need; COMPILER may be `rustc`. Goes on where it was stopped.
    tools/slowcrates.py show COMPILER           the worst by derust's time / rustc's, and by derust's time / size, with the medians
    tools/slowcrates.py again COMPILER CRATE    calls the compiler once more as `run` did for these crates, and prints the times
    tools/slowcrates.py choose COMPILER CRATE.. keeps the calls of `run` for these crates and for all that they need, for `watch`
    tools/slowcrates.py watch COMPILER          repeats the kept calls without cargo and says which take over 1.5 times the
                                                instructions of the last time. For after each landing: some minutes at most
        -O            with --release
        -n N          so many lines of each order (20)

For the machine with target/apps (tools/apps.py). What counts is the processor time of each single call of the compiler, so
other jobs do little harm. All programs share a target folder for each compiler, so nothing is compiled twice. derust works
with one thread and is stopped after 60 s; what needs the crate is then not compiled. rustc's times stay in a file with its
version in the name, so that later runs need only derust.
Everything is below $APPS/slow: `source` the programs, `built` what cargo makes, `*.jsonl` the calls. That may be deleted at
any time. What `watch` needs stays outside of it, in target/watch. It was made with
    run COMPILER cranelift-jit koto egui miniserve;  choose COMPILER koto egui cranelift-jit v_htmlescape   (175 calls)
    run COMPILER oxc_parser -O;                      choose COMPILER oxc_parser -O                           (98 calls)
"""
import argparse
import collections
import hashlib
import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile

import apps  # first: it says where cargo and the images of the library are
import cratetests

SLOW = f"{apps.APPS}/slow"
WATCH = f"{os.path.dirname(apps.APPS)}/watch"  # not below the folders of work, which are emptied when the disk is full
BIGTREE = "bigtree"
JOBS = "4"
PROGRAM_SECONDS = 3 * 3600
MOST_SECONDS = {"rustc": 1800}  # of processor time for one call; 60 for derust
LEAST = 0.05  # what takes less than so many seconds is no suspect
FOLDER = "@BUILT@"  # stands in a kept call for the target folder
GREW = 1.5
SMALL = 10_000  # bytes: the time of a smaller crate says only what it links
# Stands for the compiler: notes for each call how long it took and how to do it again.
WRAPPER = """\
#!/usr/bin/python3 -I
import json, os, resource, sys

arguments = sys.argv[1:]
if any(x.startswith("--print") for x in arguments) or "-vV" in arguments or "___" in arguments:
    os.execvp("rustc", ["rustc", *arguments])
command = [os.environ["DERUST"], *os.environ["DERUST_FLAGS"].split(), *arguments]
if not any(x.startswith("--emit=dep-info") for x in arguments):  # a build script that tries what the compiler can do
    os.execvp(command[0], command)


def source_bytes():
    # Cargo asks for a list of the files that were read.
    out = arguments[arguments.index("--out-dir") + 1]
    name = arguments[arguments.index("--crate-name") + 1]
    extra = next((x[15:] for x in arguments if x.startswith("extra-filename=")), "")
    with open(f"{out}/{name}{extra}.d") as f:
        files = {line[:-2] for line in f if line.endswith(".rs:\\n")}
    return sum(os.path.getsize(x.replace("\\\\ ", " ")) for x in files)


child = os.fork()
if child == 0:
    seconds = int(os.environ["SLOW_SECONDS"])
    resource.setrlimit(resource.RLIMIT_CPU, (seconds, seconds + 5))
    os.execvp(command[0], command)
_, status, used = os.wait4(child, 0)
code = os.waitstatus_to_exitcode(status)
known = os.environ["SLOW_KNOWN"].split(",")
call = {
    "package": os.environ["CARGO_PKG_NAME"],
    "version": os.environ["CARGO_PKG_VERSION"],
    "code": code,
    "seconds": round(used.ru_utime + used.ru_stime, 4),
    "bytes": source_bytes() if code == 0 else 0,
    "arguments": arguments,
    "directory": os.getcwd(),
    "environment": {k: v for k, v in os.environ.items() if k not in known},
}
with open(os.environ["SLOW_CALLS"], "a") as f:
    f.write(json.dumps(call) + "\\n")
sys.exit(code if code >= 0 else 128 - code)
"""

Key = collections.namedtuple("Key", "package version crate kind features")


# ---- compile ----


class Program(apps.Built):
    """A program of the list, whose crates go into the target folder that all programs share."""

    def __init__(self, app, args):
        os.makedirs(SLOW, exist_ok=True)
        super().__init__(app, SLOW, args.compiler, args)
        self.sources = f"{SLOW}/source/{app.name}"
        self.target = built_folder(args)
        with open(f"{SLOW}/wrapper", "w") as f:
            f.write(WRAPPER)
        self.flags = "" if args.compiler == "rustc" else "-j 1"
        known = [*os.environ, "SLOW_KNOWN", "SLOW_CALLS", "SLOW_SECONDS", "DERUST", "DERUST_FLAGS", "RUSTC"]
        self.environment.update(
            RUSTC=f"{SLOW}/wrapper",
            CARGO_TARGET_DIR=self.target,
            CARGO_PROFILE_RELEASE_DEBUG="0",
            CARGO_PROFILE_RELEASE_LTO="off",  # else all the work is in the last call
            CARGO_PROFILE_RELEASE_CODEGEN_UNITS="16",
            SLOW_KNOWN=",".join(known),
            SLOW_CALLS=calls_file(args),
            SLOW_SECONDS=str(MOST_SECONDS.get(args.compiler, 60)),
        )

    def compile(self):
        kinds = [*self.library(), "--bins", "--examples", "--tests"]
        return self.cargo("build", "--keep-going", *kinds, "-j", JOBS, *self.options, *self.asked)


def name_of(args):
    """Of the files and folders for a compiler."""
    if args.compiler == "rustc":
        name = "rustc-" + cratetests.rustversion.VERSION
    else:
        with open(args.compiler, "rb") as f:
            name = "derust-" + hashlib.sha256(f.read()).hexdigest()[:12]
    return name + ("-O" if args.O else "")


def calls_file(args):
    return f"{SLOW}/{name_of(args)}.jsonl"


def built_folder(args):
    return f"{SLOW}/built/{name_of(args)}"


def prepare(app, project):
    """The sources, and the versions of all that the program needs: they stay, so that each run compiles the same."""
    if os.path.exists(f"{project.sources}/Cargo.lock"):
        return None
    shutil.rmtree(project.sources, ignore_errors=True)
    if app.name == BIGTREE:
        shutil.copytree(f"{apps.ROOT}/tests/bigtree", project.sources)
    elif not cratetests.unpack(f"{app.name}-{app.version}", project.sources):
        return "not fetched: tools/apps.py run does that"
    return project.resolve()


def one(args):
    app = apps.read_app(args.line)
    project = Program(app, args)
    problem = prepare(app, project)
    if problem:
        sys.exit(problem)
    code, _, said = project.compile()
    if code != 0:
        print(sum(line.startswith("error") for line in said.splitlines()), "errors")


def start(app, args):
    """One program in a process of its own, behind other work of the machine."""
    if shutil.disk_usage(SLOW).free < apps.FREE:
        return "no room on the disk"
    command = [sys.executable, os.path.abspath(__file__), "one", args.compiler, apps.line_of(app), *(["-O"] if args.O else [])]
    if os.path.exists(apps.BUSY):
        command = [apps.BUSY, "timeout", str(PROGRAM_SECONDS), *command]
    done = subprocess.run(command, capture_output=True, text=True, errors="replace", stdin=subprocess.DEVNULL, env={"LATER": "1", **os.environ})
    return (done.stdout + done.stderr).strip()[-600:]


def run(args):
    os.makedirs(f"{SLOW}/built", exist_ok=True)
    if args.compiler != "rustc":
        subprocess.run([args.compiler, "--make-std", cratetests.HOST], check=True, stdin=subprocess.DEVNULL)
    programs = [*apps.read_list(), apps.App(BIGTREE, "-", [], [])]
    for app in programs:
        if not args.names or app.name in args.names:
            print(app.name, start(app, args), flush=True)
    show(args)


# ---- read what was noted ----


def value_after(arguments, option):
    return arguments[arguments.index(option) + 1] if option in arguments else ""


def key_of(call):
    arguments = call["arguments"]
    kind = "test" if "--test" in arguments else value_after(arguments, "--crate-type")
    features = sorted(x[9:-1] for x in arguments if x.startswith('feature="'))
    return Key(call["package"], call["version"], value_after(arguments, "--crate-name"), kind, " ".join(features))


def read_calls(path):
    if not os.path.exists(path):
        return []
    with open(path) as f:
        return [json.loads(line) for line in f]


def fastest(calls):
    """{key: call}. Cargo compiles some crates more than once with the same features, for other versions of what they need."""
    best = {}
    for call in calls:
        key = key_of(call)
        if key not in best or call["seconds"] < best[key]["seconds"]:
            best[key] = call
    return best


def line(key, call, theirs, number):
    rustc = f"{theirs['seconds']:8.2f}" if theirs else "       -"
    features = f" [{key.features[:50]}]" if key.features else ""
    return f"{number:9.2f} {call['seconds']:8.2f} {rustc} {call['bytes'] / 1000:8.0f}  {key.package} {key.version} {key.kind} {key.crate}{features}"


def show_order(title, numbers, ours, theirs, count):
    print(f"\n{title}; median {statistics.median(numbers.values()):.3f} of {len(numbers)}")
    print(f"{'':>9} {'derust s':>8} {'rustc s':>8} {'kB':>8}")
    suspects = [key for key in numbers if ours[key]["seconds"] >= LEAST]
    for key in sorted(suspects, key=lambda key: -numbers[key])[:count]:
        print(line(key, ours[key], theirs.get(key), numbers[key]))


def show(args):
    calls = read_calls(calls_file(args))
    ours = fastest(call for call in calls if call["code"] == 0)
    if not ours:
        sys.exit("nothing was compiled")
    rustc = argparse.Namespace(compiler="rustc", O=args.O)
    theirs = fastest(call for call in read_calls(calls_file(rustc)) if call["code"] == 0)
    stopped = {key_of(call): call for call in calls if call["code"] < 0}
    failed = {key_of(call) for call in calls if call["code"] > 0} - set(ours)
    print(f"{len(ours)} crates compiled, {len(failed)} rejected, {len(stopped)} ended by a signal")
    for key, call in stopped.items():
        print(line(key, call, theirs.get(key), call["code"]))
    ratios = {key: call["seconds"] / theirs[key]["seconds"] for key, call in ours.items() if key in theirs}
    if ratios and args.compiler != "rustc":
        show_order("derust's time / rustc's", ratios, ours, theirs, args.n)
    sizes = {key: call["seconds"] * 1e6 / call["bytes"] for key, call in ours.items() if call["bytes"] >= SMALL}
    show_order("microseconds for each byte of source", sizes, ours, theirs, args.n)


# ---- some crates again ----


def repeat(call, compiler, folder, flags=()):
    """Calls `compiler` once more as `call` says, but for what it writes, which goes to `folder`: (exit code, seconds,
    millions of instructions, what it said). Beside other work a call may take twice the seconds; the instructions stay the same.
    perf counts inside the sandbox, which does not pass on how long that took what runs in it."""
    arguments = list(call["arguments"])
    out = arguments.index("--out-dir") + 1
    if not arguments[out].startswith(folder + "/"):
        arguments[out] = folder
    environment = {"PATH": f"{cratetests.toolchain()}/bin:/usr/bin:/bin", "HOME": folder, "TMPDIR": folder, **call["environment"]}
    environment.update(DERUST_CACHE=cratetests.CACHE, DERUST_STRICT="1")
    readable = [cratetests.CARGO_HOME, cratetests.CACHE, os.path.dirname(compiler), f"{SLOW}/source", f"{SLOW}/built", WATCH]
    counter = ["perf", "stat", "-x", ",", "-e", "task-clock,instructions:u", "-o", f"{folder}/counted"]
    command = cratetests.sandboxed([*counter, compiler, "-j", "1", *flags, *arguments], folder, readable)
    done = subprocess.run(command, cwd=call["directory"], env=environment, capture_output=True, text=True, errors="replace", timeout=300)
    with open(f"{folder}/counted") as f:
        milliseconds, instructions = (float(line.split(",")[0]) for line in f if "," in line)
    return done.returncode, milliseconds / 1000, instructions / 1e6, done.stdout + done.stderr


def again(args):
    calls = fastest(read_calls(args.calls or calls_file(args)))
    folder = f"{SLOW}/again"
    os.makedirs(folder, exist_ok=True)
    for key, call in calls.items():
        if key.package not in args.names:
            continue
        code, seconds, instructions, said = repeat(call, args.compiler, folder, args.flags.split())
        print(f"{seconds:8.2f} s, was {call['seconds']:.2f}, {instructions:.0f} M instructions, exit {code}  {' '.join(key)[:120]}", flush=True)
        if args.flags or code:
            print(said[-4000:])


# ---- a fixed choice of calls after each landing ----


def file_name(arguments):
    """Of what the call makes, without `lib` and the ending."""
    extra = next((x[15:] for x in arguments if x.startswith("extra-filename=")), "")
    return value_after(arguments, "--crate-name") + extra


def needed_names(call):
    """The `file_name`s of the crates that the call names. What these need was named in their own calls."""
    paths = [x.split("=", 1)[1] for x in call["arguments"] if "=" in x and x.endswith((".rlib", ".rmeta", ".so"))]
    return [os.path.basename(x).removeprefix("lib").rsplit(".", 1)[0] for x in paths]


def with_all_needed(calls, packages):
    by_name = {file_name(call["arguments"]): call for call in calls}
    waiting = [name for name, call in by_name.items() if call["package"] in packages]
    wanted = set()
    while waiting:
        name = waiting.pop()
        if name not in wanted:
            wanted.add(name)
            waiting += needed_names(by_name[name])
    return [call for name, call in by_name.items() if name in wanted]


def kept_folder(args):
    return f"{WATCH}/kept{'-O' if args.O else ''}"


def choose(args):
    """The calls in the order in which they ended, so what one needs stands before it; what build scripts made; and the
    sources of the programs. Those of all other crates are in cargo's registry."""
    calls = with_all_needed([c for c in read_calls(calls_file(args)) if c["code"] == 0], args.names)
    built = built_folder(args)
    kept = kept_folder(args)
    os.makedirs(kept, exist_ok=True)
    with open(f"{kept}/calls.jsonl", "w") as f:
        for call in calls:
            program = os.path.relpath(call["directory"], f"{SLOW}/source").split("/")[0]
            if program != "..":
                shutil.copytree(f"{SLOW}/source/{program}", f"{kept}/source/{program}", dirs_exist_ok=True, symlinks=True)
            f.write(json.dumps(call).replace(built, FOLDER).replace(f"{SLOW}/source", f"{kept}/source") + "\n")
            made = call["environment"].get("OUT_DIR", "")
            if os.path.isdir(made):
                shutil.copytree(made, made.replace(built, f"{kept}/made"), dirs_exist_ok=True, symlinks=True)
    print(f"{len(calls)} calls kept, {sum(c['seconds'] for c in calls):.0f} s")


def watch(args):
    kept = kept_folder(args)
    if not os.path.exists(f"{kept}/calls.jsonl"):
        print(f"FAILED: nothing was compared, as {kept} has no calls: make them with `run` and `choose`, see --help")
        sys.exit(1)
    # Two batches may be looked at at the same time.
    with tempfile.TemporaryDirectory(prefix="built", dir=WATCH) as built:
        shutil.copytree(f"{kept}/made", built, symlinks=True, dirs_exist_ok=True)
        problems = watch_in(built, kept, args)
    sys.exit(bool(problems))


def watch_in(built, kept, args):
    """Repeats the kept calls, which write to `built`. Gives what there is to look at."""
    subprocess.run([args.compiler, "--make-std", cratetests.HOST], check=True, stdin=subprocess.DEVNULL)
    counts = {}
    failed = []
    with open(f"{kept}/calls.jsonl") as f:
        calls = [json.loads(line.replace(FOLDER, built)) for line in f]
    for call in calls:
        os.makedirs(value_after(call["arguments"], "--out-dir"), exist_ok=True)
        code, _, counts[file_name(call["arguments"])], said = repeat(call, args.compiler, built)
        if code != 0:
            failed.append(f"FAILED: {file_name(call['arguments'])}: exit {code} {said[-300:]}")
    problems = failed + compared(counts, f"{kept}/counts.json")
    print("\n".join(problems))
    print(f"{len(calls)} crates, {sum(counts.values()) / 1000:.1f} G instructions, {len(problems)} to look at")
    return problems


def compared(counts, path):
    """Says what grew since the last time, and keeps the numbers for the next."""
    last = {}
    if os.path.exists(path):
        with open(path) as f:
            last = json.load(f)
    with open(path, "w") as f:
        json.dump(counts, f, indent=0)
    return [
        f"GREW: {name} took {count:.0f} M instructions, {last[name]:.0f} the last time"
        for name, count in counts.items()
        if name in last and count > GREW * last[name]
    ]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    actions = parser.add_subparsers(dest="action", required=True)
    for name in ("run", "show", "again", "one", "choose", "watch"):
        action = actions.add_parser(name)
        action.add_argument("compiler")
        action.add_argument("-O", action="store_true")
        action.add_argument("-n", type=int, default=20)
        if name == "one":
            action.add_argument("line")
        elif name not in ("show", "watch"):
            action.add_argument("names", nargs="*")
        if name == "again":
            action.add_argument("--flags", default="", help="more arguments for derust, as `--flags=--time`")
            action.add_argument("--calls", help="the file of another run: its crates are compiled again")
    args = parser.parse_args()
    if args.compiler != "rustc":
        args.compiler = os.path.abspath(args.compiler)
    {"run": run, "one": one, "show": show, "again": again, "choose": choose, "watch": watch}[args.action](args)


if __name__ == "__main__":
    main()

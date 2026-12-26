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
    tools/apps.py show [-O] [--unchecked] [-v]         the table of the last results, the failures by their cause, and where the time went
    tools/apps.py table [-O]             writes them into tests/apps-results.tsv: causes, with who has them, and programs
    tools/apps.py why COMPILER NAME [-O]  builds one app with COMPILER in work/why-NAME, which stays, and prints all that it says
    tools/apps.py again COMPILER NAME [CRATE..]  after `why`: only the crates that failed, each by itself
    tools/apps.py compare NAME CRATE COMPILER..  the very same call of the compiler for one crate of an app, by rustc and by each
                                         COMPILER: seconds and instructions; nothing if the calls differ or one of them fails
        --tests       the crate with its tests
        --flags=".."  for COMPILER only, as `-C borrowck=no -j1`: it is shown that they arrive
        --runs N      (2)
    tools/apps.py one ..                 one program: what `run` starts, through `busy` where there is that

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
import fcntl
import hashlib
import json
import os
import re
import shlex
import shutil
import signal
import subprocess
import sys
import time
import tomllib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
APPS = os.path.abspath(os.environ.get("APPS", f"{ROOT}/target/apps"))
os.environ.update(CARGO_HOME=f"{APPS}/cargo", DERUST_CACHE=f"{APPS}/std")
import cratetests  # reads both

LIST = f"{ROOT}/tests/apps.txt"
TABLE = f"{ROOT}/tests/apps-results.tsv"
HEAD = "# Programs and libraries that tools/apps.py builds: see there.\n"
BUSY = os.path.expanduser("~/src/derust/busy")
SEPARATOR = " $ "
UNCHECKED = "-C borrowck=no"
FREE = 70 << 30  # so many bytes stay free on the disk
BUILD_SECONDS = 1800
ONE_SECONDS = 2 * 3600
JOBS = "8"
CALL = '"$DERUST" $DERUST_FLAGS "$@"'
WRAPPER = cratetests.WRAPPER.replace('"$DERUST" "$@"', CALL)
# Writes down the processor time of each call, by package and crate. A compiler that a signal ended must look so to cargo.
TIMED = WRAPPER.replace(f"exec {CALL}", f"""crate="$CARGO_PKG_NAME $CARGO_PKG_VERSION $CARGO_CRATE_NAME"
case " $* " in *" --test "*) crate="$crate (tests)";; esac
TIMEFORMAT="%U $crate"
{{ time {CALL} 2>&3; }} 3>&2 2>> "$DERUST_TIMES"
code=$?
[ $code -le 128 ] || kill -$((code - 128)) $$
exit $code""")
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

# For `compare`: writes down each call for one crate instead of making it.
WRITER = """\
#!/usr/bin/python3 -I
import json, os, sys
with open(f"{os.path.dirname(os.path.abspath(__file__))}/calls/{os.getpid()}.json", "w") as f:
    json.dump({"arguments": sys.argv[1:], "directory": os.getcwd(), "environment": dict(os.environ)}, f)
sys.exit(1)
"""

KEPT = 2  # another number if what is kept, or how rustc is called, changes: then nothing old counts
ASKED = "APPS_ASKED"  # when `run` asked `busy` for a program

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
        self.built, self.errors = set(), {}
        self.done = {}  # what `build` gave, by the flags
        self.time = collections.Counter()  # seconds, by what they were for
        self.crates = {}  # processor time of the compiler for each crate, of the first build

    @contextlib.contextmanager
    def timed(self, what):
        started = time.time()
        try:
            yield
        finally:
            self.time[what] += time.time() - started

    def cargo(self, *arguments):
        """Its exit code, output and messages. `fetch` has the network, and all else the sandbox."""
        scratch = f"{self.directory}/tmp"
        os.makedirs(scratch, exist_ok=True)
        environment = {**self.environment, "DERUST_FLAGS": self.flags, "DERUST_TIMES": f"{self.target}.times", "CARGO_HOME": cratetests.CARGO_HOME, "RUSTUP_HOME": cratetests.RUSTUP_HOME}
        command = ["cargo", *arguments]
        if arguments[0] == "fetch":
            environment["CARGO_NET_OFFLINE"] = "false"
        else:
            environment.update(HOME=scratch, TMPDIR=scratch, PATH=f"{cratetests.toolchain()}/bin:{environment['PATH']}")
            readable = [cratetests.CARGO_HOME, cratetests.CACHE]
            readable += [os.path.dirname(self.compiler)] if self.compiler != "rustc" else []
            command = cratetests.sandboxed(command, self.directory, readable)
        cargo = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, errors="replace",
                                 cwd=self.sources, env=environment, stdin=subprocess.DEVNULL, start_new_session=True)
        try:
            out, said = cargo.communicate(timeout=BUILD_SECONDS)
        except subprocess.TimeoutExpired:
            os.killpg(cargo.pid, signal.SIGKILL)
            out, _ = cargo.communicate()
            return 1, out, f"error: more than {BUILD_SECONDS} s"
        return cargo.returncode, out, said

    def build(self):
        """{target: program} of the tests, and {target: its first error}; `built` has all targets that are there. Done once."""
        if self.flags not in self.done:
            self.done[self.flags] = self.build_now()
        programs, errors = self.done[self.flags]
        return dict(programs), dict(errors)

    def build_now(self):
        with self.timed("build without borrowck" if self.flags else "build"):
            _, out, said = self.cargo("build", "--keep-going", *self.library(), "--bins", "--examples", "--tests", "--message-format=json",
                                      "-j", JOBS, *self.options, *self.asked)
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
        # A compiler that dies has no message of its own.
        # 70: a panic that it catches, see DERUST_STRICT.
        for crash in re.findall(r"error: could not compile (`[^`]+`[^\n]*)\n\nCaused by:\n[^\n]*\((signal[^)]*|exit status: 70)\)", said):
            self.errors.setdefault(crash[0], f"error: the compiler dies: {crash[1]}")
        # What stops before there is a message for cargo, as with options that are not supported.
        for line in re.findall(r"^error(?:\[E\d+\])?: (?!could not compile|build failed|aborting due).*", said, re.M):
            self.errors.setdefault("compiler", line[:300])
        self.without = "\n".join(["for want of another crate", *self.errors.values()][:2])
        return programs, self.errors

    def tests(self, program):
        with self.timed("tests"):
            return super().tests(program)

    def one_test(self, program, test):
        with self.timed("tests"):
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
            with self.timed("commands"):
                done = subprocess.run(cratetests.sandboxed(["bash", "-c", command], self.directory), capture_output=True, text=True, errors="replace",
                                      cwd=self.sources, env=environment, timeout=cratetests.RUN_SECONDS, stdin=subprocess.DEVNULL, preexec_fn=cratetests.limits)
        except subprocess.TimeoutExpired:
            return "no end", "", ""
        return done.returncode, done.stdout, done.stderr[-1500:]


def first_error(project):
    lines = [x for x in project.said.splitlines() if x.startswith("error")]
    return (list(project.errors.values()) or ["\n".join(lines[:3])])[0]


def compare_runs(app, theirs, ours):
    """What the commands of the list say differently. A command that is not the same twice with rustc says nothing."""
    different = []
    for command in app.commands:
        wanted = theirs.runs(command)
        found = ours.runs(command)
        if found[:2] != wanted[:2] and theirs.runs(command)[:2] == wanted[:2]:
            different.append({"command": command, "rustc": [str(x)[:1500] for x in wanted], "derust": [str(x)[:1500] for x in found]})
    return different


# ---- what rustc gave ----


class Doubt(Exception):
    """Something of ours is not as rustc's side was when that was kept."""


class AgainstKept(cratetests.Comparison):
    """Our side of an app against what is kept of rustc's."""

    def __init__(self, theirs, ours, kept):
        self.theirs, self.ours, self.wanted = theirs, ours, kept["wanted"]
        self.programs, self.errors, self.failures = {}, {}, []
        self.count = self.good = sum(map(len, self.wanted.values()))

    def look_again(self, target, program, test, how):
        raise Doubt


def kept_file(app, args):
    return f"{APPS}/rustc/{app.name}-{app.version}{'-O' if args.O else ''}.json"


def kept_for(app, args):
    """What a kept file must be for. `rustc -vV` names the version and the machine."""
    version = subprocess.run(["rustc", "-vV"], capture_output=True, text=True, check=True).stdout
    return {"line": line_of(app), "rustc": version, "release": args.O, "format": KEPT}


def read_kept(app, args):
    """What rustc gave for this very line, or None."""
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


def keep(app, args, theirs, wanted):
    """Writes down what rustc gave. Each command runs twice: what is not the same then is kept as null."""
    commands = {}
    for command in app.commands:
        first, second = theirs.runs(command)[:2], theirs.runs(command)[:2]
        commands[command] = first if first == second else None
    write_json(kept_file(app, args), {
        "for": kept_for(app, args), "at": time.strftime("%Y-%m-%d %H:%M"), "manifests": read_manifests(theirs), "built": sorted(theirs.built),
        "errors": theirs.errors, "wanted": wanted, "commands": commands, "time": theirs.time, "crates": theirs.crates})


def is_slow(theirs, ours):
    """Do we take longer than half of rustc's time? A second or less may be the work of the machine."""
    return ours > 1 and ours > theirs / 2


def compare_with_kept(app, theirs, ours, kept):
    """The result if all is fine. If anything is not, or the versions are others now, `Doubt`."""
    if read_manifests(theirs) != kept["manifests"]:
        raise Doubt
    ours.build()
    both = AgainstKept(theirs, ours, kept)
    if set(kept["built"]) - ours.built:
        raise Doubt
    both.run_ours()
    if both.failures or any(wanted and list(ours.runs(command)[:2]) != wanted for command, wanted in kept["commands"].items()):
        raise Doubt
    return {"verdict": "ok", "targets": len(kept["built"]), "missing": [], "errors": {}, "tests": both.count, "good": both.good, "failures": [], "runs": []}


def write_json(path, value):
    with open(f"{path}.new", "w") as f:
        json.dump(value, f, indent=1)
    os.replace(f"{path}.new", path)


def own_errors(theirs, ours):
    """The errors of our build but for targets that rustc rejects, too."""
    return {target: error for target, error in ours.errors.items() if target not in theirs.errors}


def compare(app, args, directory):
    """The result for one app, as it goes into its file."""
    if not cratetests.unpack(f"{app.name}-{app.version}", f"{directory}/source"):
        return {"verdict": "out", "why": "not fetched"}
    theirs, ours = Built(app, directory, "rustc", args), Built(app, directory, args.compiler, args)
    ours.flags = UNCHECKED if args.unchecked else ""
    kept = read_kept(app, args)
    if kept:
        with open(f"{directory}/source/Cargo.lock", "w") as f:
            f.write(kept["manifests"]["Cargo.lock"])
    problem = theirs.resolve()
    if problem:
        return {"verdict": "out", "why": problem}
    before = {}
    try:
        if not kept:
            raise Doubt
        result = compare_with_kept(app, theirs, ours, kept)
        before, crates = kept["time"], kept["crates"]
    except Doubt:
        result = compare_both(app, args, theirs, ours)
        crates = theirs.crates
    result["slow crates"] = {name: [crates[name], seconds] for name, seconds in ours.crates.items() if name in crates and is_slow(crates[name], seconds)}
    # `seconds`: the two builds, for the table. That of rustc may be an old one.
    result["seconds"] = [round(before.get("build", theirs.time["build"])), round(ours.time["build"])]
    result["kept"] = bool(before)
    result["time"] = {f"{name}, {what}": round(seconds, 1) for name, project in (("rustc", theirs), ("derust", ours)) for what, seconds in project.time.items()}
    return result


def compare_both(app, args, theirs, ours):
    """Builds rustc's side too. What of ours is there already is not built again."""
    both = cratetests.Comparison(theirs, ours)
    if not theirs.built:
        return {"verdict": "out", "why": first_error(theirs)}
    keep(app, args, theirs, both.wanted)
    both.run_ours()
    missing = sorted(theirs.built - ours.built)
    result = {"targets": len(theirs.built), "missing": missing, "errors": own_errors(theirs, ours), "tests": both.count, "good": both.good,
              "failures": [[target, test, said[-2500:] or "(it says nothing)"] for target, test, said in both.failures]}
    result["runs"] = compare_runs(app, theirs, ours) if builds_itself(app, missing) else []
    if missing:
        ours.flags = UNCHECKED
        ours.build()
        result["missing without borrowck"] = sorted(theirs.built - ours.built)
        result["errors without borrowck"] = own_errors(theirs, ours)
        if not ours.errors and result["missing without borrowck"]:
            result["said"] = ours.said[-3000:]
    result["verdict"] = "fails" if missing or result["runs"] or both.good < both.count else "ok"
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
    app = read_app(args.line)
    waited = round(time.time() - float(os.environ.get(ASKED, time.time())), 1)
    directory = f"{APPS}/work/{app.name}{'-O' if args.O else ''}"
    shutil.rmtree(directory, ignore_errors=True)
    os.makedirs(directory)
    result = {"app": args.line, "compiler": args.key, "at": time.strftime("%Y-%m-%d %H:%M"), **compare(app, args, directory)}
    result.setdefault("time", {})["waiting for busy"] = waited
    write_json(result_file(app, args), result)
    if args.keep:
        return
    if result["verdict"] != "fails":
        shutil.rmtree(directory)
        return
    for name in os.listdir(directory):
        if name != "source":
            path = f"{directory}/{name}"
            shutil.rmtree(path) if os.path.isdir(path) else os.remove(path)


def make_images(compiler):
    """Makes all images of the library now: in the sandbox nothing can be written there."""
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
    _, _, said = project.cargo("build", "--keep-going", *project.library(), "--bins", "--examples", "--tests", "-j", JOBS, *project.options, *project.asked)
    for part in re.split(r"\n(?=error)", said):
        if part.startswith("error"):
            print(part[: args.length], end="\n\n")


def again(args):
    """Compiles the crates that failed in `why` once more, without cargo and what it builds before them. `args.crates`: only these."""
    directory = f"{APPS}/work/why-{args.name}"
    compiler = os.path.abspath(args.compiler)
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


# ---- the same call by several compilers ----


class Refused(Exception):
    """The numbers would not say what they seem to."""


def compare(args):
    """Prints times only if all compilers got the same call and ended well: numbers of different calls look just as good."""
    app = next(app for app in read_list() if app.name == args.name)
    sides = {"rustc": "rustc"}
    for compiler in map(os.path.abspath, args.compilers):
        with open(compiler, "rb") as f:
            sides[f"{os.path.basename(os.path.dirname(compiler))}/{hashlib.sha256(f.read()).hexdigest()[:8]}"] = compiler
    if len(sides) != len(args.compilers) + 1:
        sys.exit("two of the compilers are the same")
    try:
        calls, lock = {}, None
        for label, compiler in sides.items():
            calls[label], lock = kept_call(app, label, compiler, args, lock)
        need_same(calls)
        for label, compiler in sides.items():
            if compiler != "rustc":
                need_flags_arrive(label, compiler, calls[label], shlex.split(args.flags))
        rows = []
        for _ in range(args.runs):
            for label, compiler in sides.items():
                flags = [] if compiler == "rustc" else shlex.split(args.flags)
                forget_images(calls[label])
                rows += [(label, when, *measured(label, compiler, calls[label], flags)) for when in ("first", "again")]
    except Refused as why_not:
        sys.exit(f"NOT COMPARED: {why_not}")
    first = plain_call(calls["rustc"])
    print(f"the call, the same for all but for the paths of what each has built ({sum(x == '--extern' for x in first)} crates by --extern):")
    print("   ", shlex.join(without_externs(first)))
    print(f"for {', '.join(list(sides)[1:])} also: {args.flags or 'nothing'}")
    print("first: as in a new build; again: what derust has kept of it, the image of all crates that this one needs, is there")
    print(f"{'':38} {'real s':>8} {'user s':>8} {'sys s':>8} {'M instructions':>15} {'processors':>11}")
    for label, when, real, user, system, instructions in sorted(rows, key=lambda row: (list(sides).index(row[0]), row[1] == "again")):
        print(f"{label:32} {when} {real:8.2f} {user:8.2f} {system:8.2f} {instructions:15.0f} {(user + system) / real:11.1f}")


def kept_call(app, label, compiler, args, lock):
    """Builds what the crate needs with `compiler`; returns the call for the crate, which is not made, and the Cargo.lock."""
    directory = f"{APPS}/work/compare-{app.name}/{label.replace('/', '-')}"
    shutil.rmtree(directory, ignore_errors=True)
    os.makedirs(f"{directory}/calls")
    if compiler != "rustc":
        make_images(compiler)
    if not cratetests.unpack(f"{app.name}-{app.version}", f"{directory}/source"):
        raise Refused(f"the sources of {app.name} {app.version} are not here")
    project = Built(app, directory, compiler, args)
    if lock:
        # The same versions for all, and the same dependencies left out.
        for name, text in lock.items():
            with open(f"{project.sources}/{name}", "w") as f:
                f.write(text)
    problem = project.resolve()
    if problem:
        raise Refused(f"{label}: {problem}")
    lock = {}
    for name in ("Cargo.toml", "Cargo.lock"):
        with open(f"{project.sources}/{name}") as f:
            lock[name] = f.read()
    project.flags = "" if compiler == "rustc" else args.flags
    for name, text in (("write", WRITER), ("wrapper", WRAPPER.replace(f"exec {CALL}", f"""case " $* " in *" --crate-name {args.crate} "*) exec "{directory}/write" "$@";; esac
exec {CALL}"""))):
        with open(f"{directory}/{name}", "w") as f:
            f.write(text)
        os.chmod(f"{directory}/{name}", 0o755)
    _, _, said = project.cargo("build", "--keep-going", *project.library(), "--bins", "--examples", "--tests", "-j", JOBS, *project.options, *project.asked)
    calls = []
    for name in sorted(os.listdir(f"{directory}/calls")):
        with open(f"{directory}/calls/{name}") as f:
            call = json.load(f)
        call["target"], call["root"] = project.target, directory
        if ("--test" in call["arguments"]) == args.tests:
            calls.append(call)
    if len(calls) != 1:
        raise Refused(f"{label}: cargo made {len(calls)} calls for {args.crate}{' with its tests' if args.tests else ''}, not one\n{said[-1500:]}")
    calls[0]["images"] = images_in(project.target)
    return calls[0], lock


def images_in(folder):
    return {os.path.join(where, name) for where, _, names in os.walk(folder) for name in names if re.fullmatch(r"derust-set-\w+\.img", name)}


def forget_images(call):
    """Those that the call itself has made, and not the builds of the other crates before it."""
    for path in images_in(call["target"]) - call["images"]:
        os.remove(path)


def plain_call(call):
    """The arguments without what may differ: the folders of a compiler, and cargo's hashes, in which its version is."""
    words = [word.replace(call["target"], "TARGET").replace(call["root"], "ROOT") for word in call["arguments"]]
    return [re.sub(r"\b[0-9a-f]{16}\b", "HASH", word) for word in words]


def without_externs(words):
    return [word for i, word in enumerate(words) if word != "--extern" and (i == 0 or words[i - 1] != "--extern")]


def need_same(calls):
    first, *others = calls
    known = plain_call(calls[first])
    for label in others:
        words = plain_call(calls[label])
        if words != known:
            only = [f"only {name}: {shlex.join(sorted(set(a) - set(b)))}" for name, a, b in ((first, known, words), (label, words, known))]
            raise Refused(f"the calls of {first} and {label} differ, or their order does\n" + "\n".join(only))


def need_flags_arrive(label, compiler, call, flags):
    """Each flag with a wrong value must be an error, else nobody has read it. For the threads see `need_few_processors`."""
    i = 0
    while i < len(flags):
        if re.fullmatch(r"-j\d+", flags[i]):
            i += 1
            continue
        if flags[i] != "-C" or "=" not in "".join(flags[i + 1:i + 2]):
            raise Refused(f"no way is known to see whether {flags[i]} arrives (threads are asked for as -j1)")
        wrong = ["-C", flags[i + 1].split("=")[0] + "=nonsense"]
        done = called(compiler, call, [*flags[:i], *wrong, *flags[i + 2:]])
        if done.returncode == 0 or "nonsense" not in done.stdout + done.stderr:
            raise Refused(f"{label}: {shlex.join(wrong)} is no error, so nobody sees whether {shlex.join(flags[i:i + 2])} arrives")
        i += 2


def need_few_processors(label, flags, real, busy):
    """`-jN` has arrived if no more than N are at work. (derust takes a wrong number for none.)"""
    for threads in (int(x[2:]) for x in flags if re.fullmatch(r"-j\d+", x)):
        if busy > 1.1 * threads * real:
            raise Refused(f"{label}: {busy / real:.1f} processors were at work, so -j{threads} has not arrived")


def called(compiler, call, flags, before=()):
    """Makes the call in the sandbox, for `flags` behind those of cargo."""
    # Of cargo's own that is gone. Without it a compiler takes as many threads as there are cores.
    environment = {k: v for k, v in call["environment"].items() if k not in ("MAKEFLAGS", "CARGO_MAKEFLAGS", "MFLAGS")}
    readable = [cratetests.CARGO_HOME, cratetests.CACHE, *([os.path.dirname(compiler)] if compiler != "rustc" else [])]
    command = cratetests.sandboxed([*before, compiler, *call["arguments"], *flags], call["root"], readable)
    return subprocess.run(command, cwd=call["directory"], env=environment, capture_output=True, text=True, errors="replace", timeout=BUILD_SECONDS, stdin=subprocess.DEVNULL)


def measured(label, compiler, call, flags):
    """(seconds, those of the processor for the compiler and for the system, millions of instructions)"""
    counted = f"{call['root']}/counted"
    done = called(compiler, call, flags, ["perf", "stat", "-x", ",", "-o", counted, "-e", "duration_time,user_time,system_time,instructions:u"])
    if done.returncode != 0:
        errors = [json.loads(x).get("rendered") or "" for x in done.stderr.splitlines() if x.startswith("{") and '"level":"error' in x]
        raise Refused(f"{label} ends with {done.returncode}\n" + "".join(errors)[:1500] + done.stderr[-300:] * (not errors))
    with open(counted) as f:
        real, user, system, instructions = (float(line.split(",")[0]) for line in f if "," in line)
    need_few_processors(label, flags, real, user + system)
    return real / 1e9, user / 1e9, system / 1e9, instructions / 1e6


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
    return bool(known) and known["app"] == line_of(app) and (known["verdict"] == "out" or known["compiler"] == args.key)


def start(app, args):
    """Compares one app in a process of its own, behind other work of the machine."""
    if shutil.disk_usage(APPS).free < FREE:
        return "no room on the disk"
    version, said = fetch(app.name, f"={app.version}")
    if not version:
        return said.strip()[-300:]
    command = [sys.executable, os.path.abspath(__file__), "one", args.compiler, line_of(app), args.key, *(["-O"] if args.O else []), *(["--keep"] if args.keep else []), *(["--fresh"] if args.fresh else []), *(["--unchecked"] if args.unchecked else [])]
    if os.path.exists(BUSY):
        command = [BUSY, "timeout", str(ONE_SECONDS), *command]
    done = subprocess.run(command, capture_output=True, text=True, errors="replace", stdin=subprocess.DEVNULL, env={**os.environ, "LATER": "1", ASKED: str(time.time())})
    return "" if done.returncode == 0 else f"apps.py ends with {done.returncode}: {(done.stdout + done.stderr)[-600:]}"


def run(args):
    args.compiler = os.path.abspath(args.compiler)
    with open(args.compiler, "rb") as f:
        args.key = hashlib.sha256(f.read()).hexdigest()[:12]
    for folder in ("work", "results", "rustc", "cargo"):
        os.makedirs(f"{APPS}/{folder}", exist_ok=True)
    lock = open(f"{APPS}/lock", "w")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        sys.exit(f"apps.py: another run is at work in {APPS}")
    make_images(args.compiler)
    apps = [app for app in read_list() if not args.names or app.name in args.names]
    wanted = [app for app in apps if args.again or not is_done(app, args)]
    print(f"{len(wanted)} of {len(apps)} to do", flush=True)
    with concurrent.futures.ThreadPoolExecutor(args.j) as pool:
        for app, problem in zip(wanted, pool.map(lambda app: start(app, args), wanted)):
            known = read_result(app, args)
            print(problem and f"{app.name}: {problem}" or summary(app, known), flush=True)
    show(args)


def summary(app, result):
    if result["verdict"] == "out":
        return f"{'out':6}{app.name:24}{app.version:12}{result['why'].splitlines()[0][:110] if result['why'] else ''}"
    built = result["targets"] - len(result["missing"])
    checked = len(result["missing"]) - len(result.get("missing without borrowck", []))
    more = f", {checked} only without borrowck" if checked else ""
    more += f", {len(result['runs'])} commands differ" if result["runs"] else ""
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
    counts, groups, failing, results = collections.Counter(), collections.defaultdict(list), [], []
    for app in read_list():
        result = read_result(app, args)
        if not result:
            counts["to do"] += 1
            continue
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
    print_blockers(failing, None if args.verbose else 40)
    print_times(results)
    print("\n" + ", ".join(f"{count} {verdict}" for verdict, count in counts.most_common()))


def parse():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    actions = parser.add_subparsers(dest="action", required=True)
    actions.add_parser("add").add_argument("names", nargs="+")
    running, showing, single = actions.add_parser("run"), actions.add_parser("show"), actions.add_parser("one")
    running.add_argument("compiler")
    running.add_argument("names", nargs="*")
    running.add_argument("-j", type=int, default=3)
    running.add_argument("--again", action="store_true")
    for name in ("compiler", "line", "key"):
        single.add_argument(name)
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
    comparing = actions.add_parser("compare")
    comparing.add_argument("name")
    comparing.add_argument("crate")
    comparing.add_argument("compilers", nargs="+")
    comparing.add_argument("--tests", action="store_true")
    comparing.add_argument("--flags", default="")
    comparing.add_argument("--runs", type=int, default=2)
    comparing.add_argument("-O", action="store_true")
    for each in (running, single):
        each.add_argument("--keep", action="store_true")
        each.add_argument("--fresh", action="store_true")
    for each in (running, showing, writing, single):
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
        {"run": run, "one": one, "show": show, "table": write_table, "why": why, "again": again, "compare": compare}[args.action](args)


if __name__ == "__main__":
    main()

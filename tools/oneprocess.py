"""For tools/apps.py: builds in one process (DERUST_WORLD, docs/design/engine.md) what cargo has built with one process for each crate.

The wrapper that cargo calls in place of rustc notes each call of our compiler that succeeds: directory, arguments and environment. A build
script is noted when it runs, by a few lines of bash that take its place. `make_plan` puts the calls in order. What the wrapper did not build is
not in the plan, and cannot count against the engine."""
import contextlib
import glob
import os
import re
import subprocess

# In the wrapper, after a call that succeeded. With --print cargo only asks about the compiler. NUM_JOBS is set only in a build script: what that asks of a compiler is no part of the build.
NOTES = r"""
case " $* " in *" --print"*) asks=1;; *) asks=;; esac
if [ $code = 0 ] && [ -d "$DERUST_CALLS" ] && [ -z "$NUM_JOBS$asks" ]; then
    { printf 'C\0%s\0%s\0' "$PWD" $#; printf '%s\0' "$@"; env -0; } > "$DERUST_CALLS/$$"
    case "$2" in build_script_*)
        for word in "$@"; do
            [ "$before" != --out-dir ] || made="$word/$2"
            case "$word" in extra-filename=*) extra="${word#*=}";; esac
            before="$word"
        done
        made="$made$extra"
        if [ -f "$made" ] && mv "$made" "$made.real"; then
            {
                printf '#!/bin/bash\n{ printf "R\\0%%s\\0001\\0%%s\\0" "$PWD" %q; env -0; } > %q/run-$$\n' "$made" "$DERUST_CALLS"
                printf 'exec -a "$0" %q "$@"\n' "$made.real"
            } > "$made"
            chmod 755 "$made"
        fi;;
    esac
fi
"""
NOT_ITS = {"_", "SHLVL", "PWD", "OLDPWD"}  # of bash


class NotTried(Exception):
    """The engine does not take this program, and why."""


class Call:
    def __init__(self, text, outer):
        kind, self.directory, count, *rest = text.rstrip("\0").split("\0")
        self.runs = kind == "R"
        self.words = rest[: int(count)]
        pairs = (pair.partition("=")[::2] for pair in rest[int(count) :])
        # What all calls have, the process of the engine has too.
        self.environment = {name: value for name, value in pairs if name not in NOT_ITS and not name.startswith("DERUST") and outer.get(name) != value}
        self.name = self.value("--crate-name")
        self.kinds = {kind for word, following in zip(self.words, self.words[1:]) if word == "--crate-type" for kind in following.split(",")}
        self.library = bool(self.kinds & {"lib", "rlib"})

    def value(self, option):
        return self.words[self.words.index(option) + 1] if option in self.words else None

    def option(self, name):
        """What the last `-C name=VALUE` says."""
        return next((word.partition("=")[2] for word in reversed(self.words) if word.startswith(name + "=")), "")

    def file(self):
        """What it makes, without the ending of a library."""
        return f"{self.value('--out-dir')}/{'lib' if self.library or 'proc-macro' in self.kinds else ''}{self.name}{self.option('extra-filename')}"

    def externs(self):
        return [re.sub(r"\.(rmeta|rlib|so)$", "", following.partition("=")[2]) for word, following in zip(self.words, self.words[1:]) if word == "--extern" and "=" in following]


def read_calls(folder, outer):
    calls = []
    for name in sorted(os.listdir(folder)):
        with open(f"{folder}/{name}", errors="replace") as f:
            calls.append(Call(f.read(), outer))
    return calls


def in_order(calls):
    """[(call, the numbers of those it needs)], each after what it needs, and why others are left out."""
    makers = {call.file(): call for call in calls if not call.runs}
    scripts = {call.environment["OUT_DIR"]: call for call in calls if call.runs}
    order, number, dropped = [], {}, []

    def needs(call):
        if call.runs:
            wanted = [makers[call.words[0]]]
            told = [value for name, value in call.environment.items() if name.startswith("DEP_")]
            return wanted + [script for out, script in scripts.items() if script is not call and any(value.startswith(os.path.dirname(out) + "/") for value in told)]
        wanted = [makers.get(file, file) for file in call.externs()]
        script = scripts.get(call.environment.get("OUT_DIR"))
        return wanted + ([script] if script else [])

    def visit(call):
        """Its number, or None if it cannot be in the plan."""
        if id(call) in number:
            return number[id(call)]
        number[id(call)] = None
        if not call.runs and call.kinds and not call.kinds & {"lib", "rlib", "bin", "proc-macro"}:
            dropped.append(f"{call.name} is a {' and '.join(sorted(call.kinds))}")
            return None
        wanted = []
        for other in needs(call):
            if isinstance(other, str):
                raise NotTried(f"no call has made {os.path.basename(other)}")
            wanted.append(visit(other))
        if None in wanted:
            return None
        number[id(call)] = len(order)
        order.append((call, sorted(set(wanted))))
        return number[id(call)]

    for call in calls:
        visit(call)
    return order, dropped


def trimmed(words):
    """Without the options that say how cargo wants the messages."""
    return [word for word in words if not word.startswith(("--json", "--error-format", "--diagnostic-width"))]


def make_plan(folder, outer, old, new, plan, more=()):
    """Writes `plan` from the calls noted in `folder`, with the directory `new` in place of `old`, and makes the directories that it needs.
    `outer`: the environment of cargo; `more`: options for all compilations. Returns the calls in it, and what was left out."""
    calls = read_calls(folder, outer) if os.path.isdir(folder) else []
    if not calls:
        raise NotTried("no plan: no call was noted")
    levels = {call.option("opt-level") or "0" for call in calls if not call.runs}
    if levels != {"0"}:
        raise NotTried("no plan: crates with an opt-level in the dev profile")
    order, dropped = in_order(calls)
    if not any(not call.runs and not call.library for call, _ in order):
        raise NotTried("no plan: " + (dropped or ["there is no program"])[0])
    moved = lambda text: text.replace(f"{old}/", f"{new}/")
    with open(plan, "w") as f:
        for call, needs in order:
            kind = "R" if call.runs else "L" if call.library else "P"
            parts = [kind, " ".join(map(str, needs)), *trimmed(call.words), *(() if call.runs else more), *(f"\x1e{name}={value}" for name, value in call.environment.items()), "\x1d" + call.directory]
            f.write(moved("\x1f".join(parts)).replace("\r", " ").replace("\n", " ") + "\n")
    for call, _ in order:
        for path in (call.environment.get("OUT_DIR"), None if call.runs else call.value("--out-dir")):
            if path:
                os.makedirs(moved(path), exist_ok=True)
    return [call for call, _ in order], dropped


def with_own_allocator(calls):
    """The programs among the calls with a `#[global_allocator]`, in themselves or in a crate that they use. An engine up to main 165 gives them that of the system, and says nothing."""
    makers = {call.file(): call for call in calls if not call.runs}
    has = {}

    def names(call):
        root = next((f"{call.directory}/{word}" if not word.startswith("/") else word for word in call.words if word.endswith(".rs")), "")
        folder = os.path.dirname(root) if os.path.basename(root) in ("lib.rs", "main.rs", "mod.rs") else root[:-3]
        for file in [root, *glob.glob(f"{folder}/**/*.rs", recursive=True)]:
            with contextlib.suppress(OSError), open(file, errors="replace") as f:
                if re.search(r"(?m)^\s*#\[global_allocator\]", f.read()):
                    return True
        return False

    def uses(call):
        if call.file() not in has:
            has[call.file()] = names(call) or any([uses(makers[file]) for file in call.externs() if file in makers and "proc-macro" not in makers[file].kinds])
        return has[call.file()]

    return [call.name for call in makers.values() if not call.library and "proc-macro" not in call.kinds and uses(call)]


def link_programs(calls, old, new):
    """Gives programs and examples the second names that cargo has given them on its side, `debug/NAME`: tests and commands call these."""
    for call in calls:
        name = call.environment.get("CARGO_BIN_NAME")
        for folder in ("debug", "debug/examples") if name and "bin" in call.kinds else ():
            there, here, made = f"{old}/{folder}/{name}", f"{new}/{folder}/{name}", call.file().replace(f"{old}/", f"{new}/")
            if os.path.exists(there) and os.path.samefile(there, call.file()) and os.path.exists(made) and not os.path.exists(here):
                os.makedirs(os.path.dirname(here), exist_ok=True)
                os.link(made, here)


def cause(said):
    """The line of the output that says why the engine failed."""
    lines = said.splitlines()
    for wanted in (r"panicked at", r"error(\[E\d+\])?: ", r"project: crate "):
        for i, line in enumerate(lines):
            if re.search(wanted, line) and not re.match(r"error: aborting", line):
                return line.strip() + (" " + lines[i + 1].strip() if "panicked at" in line and i + 1 < len(lines) else "")
    return lines[-1] if lines else "it says nothing"


def make_images(compiler, directory):
    """Has the images of the library made that builds in one process stand on: with what tests need, with what macros need, and with both. In the sandbox nothing can be written there.
    With -j: without it, a build that makes the image for tests and macros dies (27 December 2026)."""
    os.makedirs(directory, exist_ok=True)
    with open(f"{directory}/x.rs", "w") as f:
        f.write("")
    with open(f"{directory}/main.rs", "w") as f:
        f.write("fn main() {}\n")
    kinds = {"tests": ["--test", "x.rs"], "macros": ["--crate-type", "proc-macro", "x.rs"], "plain": ["--crate-type", "bin", "main.rs"]}
    for parts in (["plain"], ["tests"], ["macros"], ["tests", "macros"]):
        with open(f"{directory}/plan", "w") as f:
            for name in parts:
                f.write("\x1f".join(["P", "", "--crate-name", name, "--edition=2021", *kinds[name], "--out-dir", directory, "--emit=link", "\x1d" + directory]) + "\n")
        subprocess.run([compiler, "x.rs", "-j1"], check=True, cwd=directory, env={**os.environ, "DERUST_WORLD": f"{directory}/plan"}, stdin=subprocess.DEVNULL, timeout=60)

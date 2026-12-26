#!/usr/bin/env python3
"""Makes a crate that rustc takes and derust rejects as small as it can be, while both still say the same.

    tools/appreduce.py COMPILER APP CRATE TEXT [-s SECONDS] [-o FILE]

APP is a program of tests/apps.txt, CRATE the crate in it that fails (its name with `_`), and TEXT a part of the error. The crates that
CRATE needs are built once with each compiler. The files of CRATE become one, and what is left of that lies in FILE (reduced.rs) at the end;
`arguments` beside it says how it was compiled.

For the machine for tests, below $APPS as with tools/apps.py. Nothing that is made here is run, but for the build scripts and macros of
the crates, in the sandbox of apps.py.
"""
import argparse
import os
import re
import resource
import shlex
import shutil
import subprocess
import sys
import time

import apps

SECONDS_EACH = 60
OPENING, CLOSING = "{([", "})]"
NOT_CODE = re.compile(r'"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])\'|//.*')
DROPPED = re.compile(r"\s*(//|#!?\[(doc|deny|forbid|warn|expect|no_std|cfg_attr\(docsrs).*\]\s*$)")
MODULE = re.compile(r"\s*(pub(?:\([^)]*\))? )?mod (\w+);")


# ---- how the crate is compiled ----


def build(app, directory, compiler):
    """Builds `app`; what cargo says shows each call of the compiler with its variables."""
    os.makedirs(directory)
    apps.cratetests.unpack(f"{app.name}-{app.version}", f"{directory}/source")
    project = apps.Built(app, directory, compiler, argparse.Namespace(O=False))
    problem = project.resolve()
    if problem:
        sys.exit(problem)
    return project.cargo("build", "-vv", "--keep-going", *project.library(), "--bins", "--examples", "--tests", "-j", apps.JOBS, *project.asked)[2]


def call_of(crate, said):
    """The variables and arguments with which the compiler was called for `crate`, as a library."""
    for line in said.splitlines():
        if f"--crate-name {crate} " in line and "--crate-type" in line and " --test " not in line and "`" in line:
            words = shlex.split(line[line.index("`") + 1:line.rindex("`")])
            start = next(i for i, word in enumerate(words) if word == "--crate-name")
            variables = dict(word.split("=", 1) for word in words[:start] if re.match(r"\w+=", word))
            return variables, words[start:]
    sys.exit(f"appreduce.py: no call for `{crate}`:\n{said[-1500:]}")


class Compiler:
    """One of the two, and how it compiles the crate."""

    def __init__(self, command, variables, arguments, directory):
        self.root = next(word for word in arguments if word.endswith(".rs"))
        folder = variables.get("CARGO_MANIFEST_DIR", directory)
        kept, skip = [], False
        for word in arguments:
            if skip or word == self.root or word.startswith(("--error-format", "--json", "--emit")):
                skip = False
            elif word in ("--out-dir", "--emit"):
                skip = True
            else:
                kept.append(word)
        self.command = [*command, *kept, "-A", "warnings"]
        self.environment = {**os.environ, **variables}
        self.directory = directory
        self.root = os.path.join(folder, self.root)

    def compile(self, path, *arguments):
        """The exit code and the messages."""
        command = [*self.command, path, "--out-dir", self.directory, *arguments]
        try:
            done = subprocess.run(command, capture_output=True, text=True, errors="replace", env=self.environment, cwd=self.directory,
                                  timeout=SECONDS_EACH, preexec_fn=lambda: resource.setrlimit(resource.RLIMIT_CPU, (SECONDS_EACH, SECONDS_EACH)))
        except subprocess.TimeoutExpired:
            return -1, ""
        return done.returncode, done.stderr or f"signal {-done.returncode}"


# ---- its text ----


def joined(path, folder):
    """The lines of the file at `path`, with those of its modules, which lie in `folder`, in their places."""
    lines = []
    with open(path) as file:
        for line in file:
            module = MODULE.match(line)
            inner = f"{folder}/{module[2]}" if module else ""
            found = next((x for x in (f"{inner}.rs", f"{inner}/mod.rs") if module and os.path.exists(x)), None)
            if found:
                lines += [f"{module[1] or ''}mod {module[2]} {{\n", *joined(found, inner), "}\n"]
            elif not DROPPED.match(line):
                lines.append(line)
    return lines


def pieces(lines, depth):
    """(start, end) of what stands on lines of its own at `depth` levels of brackets."""
    level, start, found = 0, None, []
    for i, line in enumerate(lines):
        code = NOT_CODE.sub("", line)
        if start is None and level == depth:
            start = i
        level += sum(code.count(c) for c in OPENING) - sum(code.count(c) for c in CLOSING)
        if level < depth:
            start = None
        elif start is not None and level == depth and re.search(r"[;},\])]\s*$", code):
            found.append((start, i + 1))
            start = None
    return found


def without(lines, some):
    """`lines` but for the pieces `some`, which are in order."""
    left, at = [], 0
    for start, end in some:
        left += lines[at:start]
        at = end
    return left + lines[at:]


def bodies(lines):
    """`lines` with each body of a fn on lines of its own replaced by `loop {}`, as (start, end, new lines)."""
    for i, line in enumerate(lines):
        if re.match(r"\s*(pub(\([^)]*\))? |const |unsafe |async )*fn ", line):
            indent = re.match(r"\s*", line)[0]
            open_line = next((j for j in range(i, min(i + 30, len(lines))) if lines[j].rstrip().endswith("{")), None)
            close = open_line and next((j for j in range(open_line + 1, len(lines)) if lines[j].rstrip() == indent + "}"), None)
            if close and close > open_line + 1 and lines[open_line + 1].strip() != "loop {}":
                yield open_line + 1, close


# ---- the search ----


class Search:
    def __init__(self, theirs, ours, text, path, seconds):
        self.theirs, self.ours, self.text, self.path = theirs, ours, text, path
        self.until = time.time() + seconds

    def wanted(self, lines):
        """Does rustc still take it, and does derust still say the same?"""
        with open(self.path, "w") as file:
            file.write("".join(lines))
        code, said = self.ours.compile(self.path, "--emit=metadata,link")
        return code != 0 and self.text in said and self.theirs.compile(self.path, "--emit=metadata")[0] == 0

    def late(self):
        return time.time() > self.until

    def empty_bodies(self, lines):
        """First all bodies at once in halves, then smaller parts of them."""
        size = max(1, len(list(bodies(lines))))
        while size and not self.late():
            i = 0
            while not self.late():
                some = list(bodies(lines))[i:i + size]
                if not some:
                    break
                less = lines
                for start, end in reversed(some):
                    less = [*less[:start], "loop {}\n", *less[end:]]
                if self.wanted(less):
                    lines = less
                else:
                    i += size
            size //= 2
        return lines

    def drop_pieces(self, lines, depth):
        size = max(1, len(pieces(lines, depth)) // 2)
        while size and not self.late():
            i = 0
            while not self.late():
                some = pieces(lines, depth)[i:i + size]
                if not some:
                    break
                less = without(lines, some)
                if self.wanted(less):
                    lines = less
                else:
                    i += size
            size //= 2
        return lines

    def reduce(self, lines):
        before = None
        while before != len(lines) and not self.late():
            before = len(lines)
            lines = self.empty_bodies(lines)
            for depth in range(6):
                lines = self.drop_pieces(lines, depth)
                print(f"depth {depth}: {len(lines)} lines", flush=True)
        return lines


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ("compiler", "app", "crate", "text"):
        parser.add_argument(name)
    parser.add_argument("-s", dest="seconds", type=float, default=1800)
    parser.add_argument("-o", dest="output", default="reduced.rs")
    args = parser.parse_args()
    app = next(app for app in apps.read_list() if app.name == args.app)
    directory = f"{apps.APPS}/work/reduce-{args.crate}"
    shutil.rmtree(directory, ignore_errors=True)
    compilers = []
    for name, compiler, command in (("rustc", "rustc", ["rustc"]), ("derust", os.path.abspath(args.compiler), [os.path.abspath(args.compiler)])):
        call = call_of(args.crate, build(app, f"{directory}/{name}", compiler))
        os.makedirs(f"{directory}/{name}/out")
        compilers.append(Compiler(command, *call, f"{directory}/{name}/out"))
    theirs, ours = compilers
    search = Search(theirs, ours, args.text, f"{directory}/lib.rs", args.seconds)
    lines = joined(ours.root, os.path.dirname(ours.root))
    print(f"{len(lines)} lines at first", flush=True)
    if not search.wanted(lines):
        path = search.path
        sys.exit(f"appreduce.py: as one file it is not the same\nrustc: {theirs.compile(path)[1][:1500]}\nderust: {ours.compile(path)[1][:800]}")
    lines = search.reduce(lines)
    with open(args.output, "w") as file:
        file.write("".join(lines))
    with open(f"{os.path.dirname(os.path.abspath(args.output))}/arguments", "w") as file:
        file.write(shlex.join(ours.command) + "\n")
    shutil.rmtree(directory)
    print("".join(lines))


if __name__ == "__main__":
    main()

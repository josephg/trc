#!/usr/bin/env python3
"""editfuzz.py DERUST [-n N] [-s SEED] [-j JOBS] [--row EDITS] [--every K] [--keep DIR] [-v]: long rows of random edits, right and wrong ones, against clean builds (docs/design/engine.md).

A process that stays builds a project of tools/projectfuzz.py again after each edit: a number, a line or a comment that moves what is behind it, a new fn, an error of types or syntax,
something to warn of, something that a lint denies, or the way back to a text that was there before. Now and then it builds twice without an edit. After every K-th edit (default: each) a
new process builds the same text. Exit code and programs have to be equal, and so has what is said of the crate that was edited: all errors and warnings with their places.
A row goes on after a fault. At the end stands how the memory of the process has grown.

Faults in `KNOWN` are counted and do not fail; the last column says where they are written down. Kinds: EXIT, PROGRAM, ERRORS, WARNINGS, AGAIN (building once more gives something
else), RESTART (it asks for a new process), DIED."""
import argparse
import os
import random
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import projectfuzz

SECONDS = 60  # for one build
# (kind, sort of edit or None for any): what it is.
KNOWN = {}

NUMBER = re.compile(r"\b\d{3,}\b")


def at_number(put):
    """An edit that writes something else for one of the numbers."""

    def edit(text, chance):
        numbers = list(NUMBER.finditer(text))
        if numbers:
            m = chance.choice(numbers)
            return text[: m.start()] + put(m[0]) + text[m.end() :]

    return edit


def before_fn(text, chance):
    """Something in front of a fn on its line: only columns change."""
    fns = list(re.finditer(r"\bpub fn \w+", text))
    if fns:
        at = chance.choice(fns).start()
        return text[:at] + "/* here */ " + text[at:]


def without_bracket(text, chance):
    ends = [m.start() for m in re.finditer(r"[})]", text)]
    if ends:
        at = chance.choice(ends)
        return text[:at] + text[at + 1 :]


EDITS = {
    "number": at_number(lambda n: str(int(n) + 1)),
    "line": lambda text, chance: text.replace("\n", "\n// This moves the lines behind it.\n", 1),
    "column": before_fn,
    "new fn": lambda text, chance: text + f"\npub fn new_{chance.randrange(10**6)}() -> u64 {{ {chance.randrange(100, 999)} }}\n",
    "wrong fn": lambda text, chance: text + f"\npub fn wrong_{chance.randrange(10**6)}() -> u64 {{ \"no number\" }}\n",
    "wrong type": at_number(lambda n: '("no number")'),
    "wrong name": at_number(lambda n: "nobody_has_this"),
    "wrong syntax": without_bracket,
    "warning": at_number(lambda n: f"{{ let idle = 1; {n} }}"),
    "denied": at_number(lambda n: f"{{ let _low: u8 = 300; {n} }}"),
    "denied late": at_number(lambda n: f"([1, 2][7] * 0 + {n})"),
}


class Stays:
    """A process that stays."""

    def __init__(self, derust, top):
        self.top, self.told = top, top / "told"
        environment = {**os.environ, "DERUST_WORLD": str(top / "plan"), "DERUST_STAY": "1", "RUSTC_BOOTSTRAP": "1"}
        self.messages = open(self.told, "wb")
        self.process = subprocess.Popen([derust, "x.rs", projectfuzz.THREADS], env=environment, cwd=top, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.messages, text=True)
        self.is_new = True

    def build(self):
        """(exit code or None if it has ended, what it said)"""
        before = self.told.stat().st_size
        clock = threading.Timer(SECONDS, self.process.kill)
        clock.start()
        try:
            if not self.is_new:
                self.process.stdin.write("build\n")
                self.process.stdin.flush()
            answer = self.process.stdout.readline().split()
        except BrokenPipeError:
            answer = []
        finally:
            clock.cancel()
        self.is_new = False
        return int(answer[1]) if answer[:1] == ["built"] else None, self.told.read_bytes()[before:].decode(errors="replace")

    def memory(self):
        """MB in use."""
        try:
            return int(re.search(r"VmRSS:\s+(\d+)", Path(f"/proc/{self.process.pid}/status").read_text())[1]) / 1024
        except (OSError, TypeError):
            said = subprocess.run(["ps", "-o", "rss=", "-p", str(self.process.pid)], capture_output=True, text=True).stdout.strip()
            return int(said) / 1024 if said else 0

    def end(self):
        try:
            self.process.stdin.close()
            self.process.wait(10)
        except (BrokenPipeError, subprocess.TimeoutExpired):
            self.process.kill()
            self.process.wait()
        self.messages.close()


def messages(text, file):
    """({errors}, {warnings}) about FILE, each with its first line and all of its places."""
    found = {"error": Counter(), "warning": Counter()}
    for part in re.split(r"\n(?=(?:error|warning)\b)|\n\n", text):
        kind = re.match(r"(error|warning)\b", part)
        places = re.findall(r"(?:-->|:::) (\S+)", part)
        if kind and any(p.rsplit(":", 2)[0].endswith(file) for p in places):
            found[kind[1]][" ".join([part.split("\n")[0], *(p.rsplit("/", 1)[-1] for p in places)])] += 1
    return found["error"], found["warning"]


def first_difference(ours, theirs):
    more, less = ours - theirs, theirs - ours
    return f"{sum(more.values())} too many, {sum(less.values())} missing; " + (f"only here: {min(more)}" if more else f"missing: {min(less)}")


def compared(stayed, new, file):
    """[(kind, what)]: STAYED and NEW are (exit code, what was said, programs)."""
    if stayed[0] != new[0]:
        return [("EXIT", f"{stayed[0]} and not {new[0]}: {projectfuzz.said(new[1] if new[0] else stayed[1])}")]
    wrong = []
    if new[0] == 0:
        other = [name for name in new[2] if stayed[2].get(name) != new[2][name]]
        if other:
            wrong.append(("PROGRAM", f"{len(other)} of {len(new[2])} are other files, {other[0]} first"))
    for kind, ours, theirs in zip(("ERRORS", "WARNINGS"), messages(stayed[1], file), messages(new[1], file)):
        if ours != theirs:
            wrong.append((kind, first_difference(ours, theirs)))
    return wrong


def clean_build(project, derust):
    """The same as `Stays.build` and the programs, by a new process that ends."""
    remove_programs(project)
    environment = {**os.environ, "DERUST_WORLD": str(project.top / "plan"), "RUSTC_BOOTSTRAP": "1"}
    try:
        done = subprocess.run([derust, "x.rs", projectfuzz.THREADS], env=environment, cwd=project.top, capture_output=True, text=True, errors="replace", timeout=SECONDS)
    except subprocess.TimeoutExpired:
        return None, "hangs", {}
    return done.returncode, done.stderr, project.bytes()


def remove_programs(project):
    for name in project.programs():
        (project.top / "one" / f"{name}-{name}").unlink(missing_ok=True)


class Row:
    """A row of edits of one project."""

    def __init__(self, seed, args, folder):
        self.args, self.chance = args, random.Random(seed)
        # Files that macros name are not watched, which is known: they are not edited here.
        self.project = projectfuzz.Project(seed, args.without)
        # Of crates that somebody works on all is said.
        for call in self.project.calls:
            if "--cap-lints" in call.words:
                at = call.words.index("--cap-lints")
                del call.words[at : at + 2]
        self.project.write(folder)
        self.project.folder("one")
        (folder / "plan").write_text(self.project.plan(folder / "one"))
        self.crates = [f"src/{c.name}.rs" for c in self.project.calls if f"src/{c.name}.rs" in self.project.files]
        # The texts of each file that a build has taken.
        self.good = defaultdict(list)
        self.faults, self.memory, self.edits = [], [], []

    def edit(self, broken):
        """(sort, file). BROKEN: the file with an error in it, if one has."""
        files, sort, file = self.project.files, None, broken
        if broken and self.chance.random() < 0.8:
            sort, text = "back", self.good[broken][-1]
        else:
            while sort is None:
                file = broken or self.chance.choice(self.crates)
                sort = self.chance.choice([*EDITS, "back"])
                text = self.chance.choice(self.good[file]) if sort == "back" else EDITS[sort](files[file], self.chance)
                if text is None or text == files[file]:
                    sort = None
        files[file] = text
        (self.project.top / file).write_text(text)
        return sort, file

    def note(self, number, sort, file, faults):
        for kind, what in faults:
            self.faults.append((kind, sort, f"edit {number}, {sort} in {file}: {what}"))
            if self.args.keep and (kind, sort) not in KNOWN and (kind, None) not in KNOWN:
                to = Path(self.args.keep) / f"{self.project.seed}-{number}-{kind}"
                shutil.rmtree(to, ignore_errors=True)
                shutil.copytree(self.project.top, to, ignore=shutil.ignore_patterns("one"))
                (to / "edits").write_text("\n".join(self.edits) + f"\n{what}\n")

    def go(self):
        project, derust = self.project, self.args.derust
        stays = Stays(derust, project.top)
        try:
            code, text = stays.build()
            if code != 0:
                return self.note(0, "nothing", "", [("INVALID", projectfuzz.said(text))])
            for file in self.crates:
                self.good[file].append(project.files[file])
            broken = None
            for number in range(1, self.args.row + 1):
                time.sleep(0.05)  # a file that was changed just before it was read is read again
                sort, file = self.edit(broken)
                self.edits.append(f"{number}: {sort} in {file}")
                code, text = stays.build()
                if code in (None, 75):
                    self.note(number, sort, file, [("DIED" if code is None else "RESTART", projectfuzz.said(text) or f"exit {stays.process.poll()}")])
                    stays.end()
                    stays = Stays(derust, project.top)
                    code, text = stays.build()
                stayed = code, text, project.bytes()
                self.memory.append(stays.memory())
                if self.chance.random() < 0.2:
                    code, _ = stays.build()
                    if code != stayed[0] or code == 0 and project.bytes() != stayed[2]:
                        self.note(number, sort, file, [("AGAIN", f"exit code {code} after {stayed[0]}")])
                if number % self.args.every == 0 or number == self.args.row:
                    new = clean_build(project, derust)
                    self.note(number, sort, file, compared(stayed, new, file))
                    is_good = new[0] == 0
                    # What the process that stays made last must lie there: it writes only programs that are due.
                    for name, made in stayed[2].items():
                        (project.top / "one" / f"{name}-{name}").write_bytes(made)
                        (project.top / "one" / f"{name}-{name}").chmod(0o755)
                else:
                    is_good = stayed[0] == 0
                broken = None if is_good else file
                if is_good:
                    self.good[file].append(project.files[file])
        finally:
            stays.end()


def row(seed, args):
    with tempfile.TemporaryDirectory(prefix=f"edits-{seed}-") as folder:
        r = Row(seed, args, Path(folder))
        r.go()
        return r


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("derust", type=os.path.abspath)
    parser.add_argument("-n", type=int, default=10, help="projects")
    parser.add_argument("-s", "--seed", type=int, default=1)
    parser.add_argument("-j", "--jobs", type=int, default=2, help="projects at a time; a build uses up to 8 threads")
    parser.add_argument("--row", type=int, default=30, help="edits of each project")
    parser.add_argument("--every", type=int, default=1, help="a clean build after every so many edits")
    parser.add_argument("--keep", help="a folder for the projects as they are at a fault that is not known")
    parser.add_argument("--without", type=lambda x: x.split(","), default=[], help=f"parts to leave out: {', '.join(projectfuzz.PARTS)}, tests")
    parser.add_argument("-v", action="store_true", help="each fault, also those that are known")
    args = parser.parse_args()
    subprocess.run([args.derust, "--make-std"], capture_output=True, timeout=600)
    count, examples, new, edits = Counter(), {}, 0, 0
    with ThreadPoolExecutor(args.jobs) as pool:
        for r in pool.map(lambda s: row(s, args), range(args.seed, args.seed + args.n)):
            edits += len(r.edits)
            for kind, sort, what in r.faults:
                known = KNOWN.get((kind, sort)) or KNOWN.get((kind, None))
                count[kind, sort, known] += 1
                examples.setdefault((kind, sort, known), f"seed {r.project.seed}, {what}")
                new += known is None
                if args.v:
                    print(f"{kind} seed {r.project.seed}, {what}")
            if len(r.memory) > 1:
                a, b = r.memory[0], r.memory[-1]
                print(f"seed {r.project.seed}: {len(r.edits)} edits of {len(r.project.calls)} calls, memory {a:.0f} MB after the first and {b:.0f} MB after the last, {(b - a) / (len(r.memory) - 1):.1f} MB for each", flush=True)
    for (kind, sort, known), n in count.most_common():
        print(f"{n:5} {kind} after `{sort}`{f' (known: {known})' if known else ''}: {examples[kind, sort, known][:400]}")
    print(f"{args.n} projects, {edits} edits: {new} faults, beside {sum(count.values()) - new} known ones")
    sys.exit(new != 0)


if __name__ == "__main__":
    main()

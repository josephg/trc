#!/usr/bin/env python3
"""verdicts.py COMPILER [KIND..] [-j JOBS] [--show N] [--keep DIR]: of how many programs does the borrow checker say what rustc says?

It is on (`-C borrowck=nll`, the rules of the stable rustc). Kinds of programs, all by default:
  invariants, loans   the small programs of tests/
  ui                  of rustc's tests/ui what is about borrows, lifetimes and moves, in one file and without options
  ui-rest             all other folders of it: whatever is compiled meets the borrow checker
  must_hold           tests/invariants/must_hold.txt: does each place ask for what must hold there? Behind the sum and not in
                      it, as `ui-rest`: these programs were written to find such places, most of which are wrong before they are done
The real programs, which rustc takes, are judged by tools/borrows.py.
What rustc rejects for another reason is left out, as its borrow checker did not look at it, and counted as `other`.
  right      the same verdict; `exact`: so are the codes and lines of the errors
  refused    rustc takes it, we do not            accepted   rustc's borrow checker rejects it, we do not
  undecided  we cannot tell, whatever rustc says
  strange    rustc takes it, and we reject it for something that is no matter of the borrow checker: not judged either
A program and its answer from rustc stand for themselves: nothing is compared with what an earlier derust said."""

import argparse
import collections
import concurrent.futures
import glob
import hashlib
import importlib.util
import json
import os
import re
import subprocess
import sys
import tempfile

import borrowcheck
import mutfuzz
import rustversion

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RUSTC = ["rustc", f"+{rustversion.VERSION}"]
# What only the borrow checker of rustc, or its check of regions, says. A name of a lifetime that is not there is none of these.
CODES = (mutfuzz.BORROWS | {"E0276", "E0312", "E0477", "E0490", "E0508", "E0509", "E0510", "E0524", "E0623", "E0759", "E0195"}) - {"E0106", "E0261", "E0726"}
UNDECIDED = re.compile("undecided|could not decide|internal compiler error|the compiler crashed")
UI = "borrowck nll lifetimes regions dropck moves variance closures higher-ranked impl-header-lifetime-elision implied-bounds late-bound-lifetimes object-lifetime reborrow self underscore-lifetime wf generic-associated-types associated-types unboxed-closures span drop static statics".split()
BEHIND = ("ui-rest", "must_hold")
Program = collections.namedtuple("Program", "kind name edition text")


# ---- programs ----

def module(path):
    spec = importlib.util.spec_from_file_location(os.path.basename(path)[:-3], path)
    found = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(found)
    return found


def invariants(kind="invariants"):
    tests = module(f"{ROOT}/tests/invariants.py")
    for path in sorted(glob.glob(f"{ROOT}/tests/invariants/*.txt")):
        name = os.path.basename(path)[:-4]
        if (name == "must_hold") != (kind == "must_hold"):
            continue
        for i, edition, head, _, _, text in tests.programs(name)[1]:
            text = f"{head}\n{text}\n"
            yield Program(kind, f"{name}:{i + 1}", edition, text if "fn main" in text else text + "fn main() {}\n")


def loans():
    import loanfuzz

    for path in sorted(glob.glob(f"{ROOT}/tests/loans/*.txt")):
        for i, line in enumerate(open(path).read().splitlines()):
            with tempfile.NamedTemporaryFile("r", suffix=".rs") as f:
                loanfuzz.write(f.name, [line.split(": ", 1)[1]])
                yield Program("loans", f"{os.path.basename(path)}:{i + 1}", "2021", open(f.name).read())


def edition_of(text, usual):
    found = re.search(r"^//@? *edition: *(\d+)", text, re.M)
    return found[1] if found else usual


def ui(rest=False):
    asked = subprocess.run([sys.executable, f"{ROOT}/tools/rusttests.py"], capture_output=True, text=True)
    top = asked.stdout.strip()
    if asked.returncode or not os.path.isdir(f"{top}/tests/ui"):
        print(f"NOT RUN: ui, no tests of rustc here: {asked.stderr.strip()[-200:]}")
        return
    folders = sorted(set(os.listdir(f"{top}/tests/ui")) - set(UI)) if rest else UI
    for folder in folders:
        for path in sorted(glob.glob(f"{top}/tests/ui/{folder}/**/*.rs", recursive=True)):
            text = open(path, errors="replace").read()
            # The solver that is stable is `current`.
            if re.search(r"^ *//@ *revisions: *current next *$", text, re.M):
                text = re.sub(r"^ *//@ *(revisions:|\[next\]).*$", "//", text, flags=re.M)
            if not re.search(r"^ *//@ *(\[|(aux|compile-flags|revisions|proc-macro|needs|only|ignore-auxiliary))|^mod \w+;", text, re.M) and "/auxiliary/" not in path:
                yield Program("ui-rest" if rest else "ui", os.path.relpath(path, top), edition_of(text, "2015"), text)


# ---- answers ----

def errors_of(command, folder):
    """[(code, line, text)] of the errors, in order."""
    try:
        done = subprocess.run(["bash", "-c", 'ulimit -t 30 -f 200000; exec "$@"', "x", *command], capture_output=True, text=True, errors="replace", stdin=subprocess.DEVNULL, cwd=folder, timeout=120,
                              env={**os.environ, "RUSTC_BOOTSTRAP": "1", "RUSTUP_AUTO_INSTALL": "0"})
    except subprocess.TimeoutExpired:
        return [("", 0, "internal compiler error: out of time")]
    found = []
    for line in done.stderr.splitlines():
        if not line.startswith("{"):
            if line.startswith("error"):
                found.append(("", 0, line))
            continue
        said = json.loads(line)
        if said.get("level", "").startswith("error") and not re.match("aborting due|one or more lifetime errors were found|Some errors", said["message"]):
            at = next((s["line_start"] for s in said["spans"] if s["is_primary"]), 0)
            found.append(((said.get("code") or {}).get("code") or "", at, said["message"]))
    if done.returncode != 0 and not found:
        found.append(("", 0, f"internal compiler error: exit {done.returncode}: {done.stderr[-200:]}"))
    return found


def of_checker(error):
    return error[0] in CODES or not error[0] and bool(mutfuzz.LIFETIMES.search(error[2]) or re.search("captured variable cannot escape|is not general enough|may outlive|cannot infer an appropriate lifetime", error[2]))


def verdict(theirs, ours):
    if any(not of_checker(e) for e in theirs):
        return "other"
    if any(UNDECIDED.search(e[2]) for e in ours):
        return "undecided"
    if not theirs and any(not of_checker(e) for e in ours):
        return "strange"
    if bool(theirs) != bool(ours):
        return "accepted" if theirs else "refused"
    return "exact" if sorted(e[:2] for e in theirs) == sorted(e[:2] for e in ours) else "right"


class Judge:
    """What rustc says of a program, kept from run to run."""

    def __init__(self, path):
        self.path = path
        self.known = json.load(open(path)) if os.path.exists(path) else {}

    def ask(self, program, folder):
        key = hashlib.sha256(f"{program.edition}\n{program.text}".encode()).hexdigest()[:24]
        if key not in self.known:
            self.known[key] = errors_of([*RUSTC, "--edition", program.edition, "-A", "warnings", "--error-format=json", "--emit=metadata", "-o", f"{folder}/r", f"{folder}/p.rs"], folder)
        return [tuple(e) for e in self.known[key]]

    def keep(self):
        os.makedirs(os.path.dirname(self.path), exist_ok=True)
        with open(self.path + ".new", "w") as f:
            json.dump(self.known, f)
        os.replace(self.path + ".new", self.path)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("compiler")
    parser.add_argument("kinds", nargs="*")
    parser.add_argument("-j", type=int, default=int(os.environ.get("CORES", 8)))
    parser.add_argument("--show", type=int, default=5, help="so many of each kind of disagreement")
    parser.add_argument("--keep", help="a folder for the programs about which we disagree")
    parser.add_argument("--answers", default=f"{ROOT}/target/verdicts/{rustversion.VERSION}.json", help="where the answers of rustc are kept")
    args = parser.parse_args()
    borrowcheck.or_not_run()
    compiler, judge = os.path.abspath(args.compiler), Judge(args.answers)
    sources = {"invariants": invariants, "loans": loans, "ui": ui, "ui-rest": lambda: ui(True), "must_hold": lambda: invariants("must_hold")}

    def look(program):
        with tempfile.TemporaryDirectory(prefix="verdict") as folder:
            with open(f"{folder}/p.rs", "w") as f:
                f.write(program.text)
            theirs = judge.ask(program, folder)
            if any(not of_checker(e) for e in theirs):
                return program, theirs, [], "other"
            ours = errors_of([compiler, "--edition", program.edition, "-A", "warnings", "-C", "borrowck=nll", "--error-format=json", "--emit=metadata", "-j", "1", "-o", f"{folder}/o", f"{folder}/p.rs"], folder)
            return program, theirs, ours, verdict(theirs, ours)

    counts, found = collections.defaultdict(collections.Counter), collections.defaultdict(list)
    with concurrent.futures.ThreadPoolExecutor(args.j) as pool:
        for kind in args.kinds or sources:
            for program, theirs, ours, what in pool.map(look, list(sources[kind]())):
                counts[kind][what] += 1
                if what not in ("exact", "right", "other"):
                    found[what].append((program, theirs, ours))
    judge.keep()
    report(counts, found, args)


def report(counts, found, args):
    for what in ("accepted", "refused", "undecided", "strange"):
        groups = collections.defaultdict(list)
        for program, theirs, ours in found[what]:
            of = ours if what != "accepted" else theirs
            wanted = {"undecided": lambda e: UNDECIDED.search(e[2]), "strange": lambda e: not of_checker(e)}.get(what, lambda e: True)
            said = next(filter(wanted, of), of[0])
            groups[said[0] or re.sub(r"`[^`]*`|\d+", "_", said[2])[:110]].append((program, said))
        if groups:
            print(f"\n{what}:")
        for name, l in sorted(groups.items(), key=lambda x: -len(x[1])):
            print(f"  {len(l):5} {name}")
            for program, said in l[:args.show]:
                print(f"          {program.kind} {program.name[:150]} (line {said[1]})")
        if args.keep:
            os.makedirs(f"{args.keep}/{what}", exist_ok=True)
            for i, (program, theirs, ours) in enumerate(found[what]):
                with open(f"{args.keep}/{what}/{program.kind}-{i}.rs", "w") as f:
                    f.write(f"// edition: {program.edition}\n// {program.name}\n// rustc: {theirs}\n// ours: {ours}\n".replace("\\n", " ") + program.text)
    print()
    columns = ("exact", "right", "accepted", "refused", "undecided", "strange", "other")
    print(f"{'':12}{'judged':>8}" + "".join(f"{c:>11}" for c in columns) + f"{'rustc says so, too':>21}")
    total = collections.Counter()
    behind = [(kind, c) for kind, c in counts.items() if kind in BEHIND]
    for kind, c in [*(x for x in counts.items() if x not in behind), ("all", total), *behind]:
        if kind not in ("all", *BEHIND):
            total.update(c)
        judged = sum(c.values()) - c["other"] - c["strange"]
        print(f"{kind:12}{judged:>8}" + "".join(f"{c[x]:>11}" for x in columns) + f"{100 * (c['exact'] + c['right']) / max(judged, 1):>20.2f}%")


main()

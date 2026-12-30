#!/usr/bin/env python3
"""tests/known_faults.txt: what is still wrong since the new core is the only one, by step of tools/check.py and by name. check.py lets a step that fails pass if
all its faults stand there. The list may only get shorter.

    tools/known_faults.py LOG..     writes it anew from what check.py --landing --all-output has said (`q log N`); several logs together: all that is in one of them

A line is `STEP | FAULT`. In the steps `run*`, `FAIL` is WRONG CODE: the program is compiled and does something else; `COMPILE-FAIL` is refused. `STEP | *` stands for a step whose faults have no names, or other ones each time: it may fail in any way, and nobody notices if it gets
worse. So look at it by hand, and give it names, or mend it, first."""
import collections
import os
import re
import sys

LIST = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "tests", "known_faults.txt")
# What is wrong there differs from run to run, or is told without a name.
AS_A_WHOLE = {
    "itself": "toml_parser: `type (Binder)` can't be compiled yet",
    "bigtree": "syn: `type (Binder)` can't be compiled yet",
    "routines": "`no core` can't be compiled yet",
    "bodies": "numbers of bodies, and hashes",
    "bodies-ui": "tells only how many",
    "warnings": "whole texts are compared",
    "build-command": "3 of its stories",
    "cpus": "core/25_intrinsics.rs and run_opt/cpu.rs: other bytes without the code of the images",
    "tempfuzz": "WRONG CODE: what `pin!` makes is dropped at the wrong time; `format_args!` and `pin!` by path",
    "tempfuzz-O": "as tempfuzz",
    "projects": "by chance programs are another file",
    "projects-asserts": "as projects",
    "body-order": "programs hang on the order in which bodies are read",
    "steady": "by chance another message",
    "after-errors": "by chance other programs than from a new process",
    "edits": "by chance other programs than from a new process",
    "edits-items": "as edits",
    "both-ways": "crashes in ceval/instances.rs and what follows from them",
    "caught": "the crashes that other steps name",
    "all-errors": "whole texts are compared",
}
FAULT = re.compile(r"^\s*(?:\d+ +)?(COMPILE-FAIL|FAIL|BAD|WORSE|GROWS|MORE|NOT COMPARED|MISSING|NO RESULT|ORACLE-[A-Z]+|new|more|fewer bodies taken)\b:? *(.*)")
# messages.py names the case that differs, full_tables.py the table and how many threads; at which edit it ends hangs on the machine.
CASE = re.compile(r"^\s*(\d+: differs)$")
TABLE = re.compile(r"^\s*(\w+=\d+, -j\d+)(?:, edit \d+)?: (crashes|ends with no answer|says nothing of a table)")
# core/traits/check.py: each line of a table that is not as expected, with its numbers.
TRAITS = re.compile(r"^\s*(check-[\w-]+): (DIFFERENT|as expected)")
CRASH = re.compile(r"^\s*CRASH panicked at ([^:]+)[\d:]*:? ?(.*)")


def faults_of(output):
    """The faults that the output of a step names. A crash counts by its file and words, as lines move."""
    found, table_of_traits = set(), None
    for line in output.splitlines():
        if traits := TRAITS.match(line):
            table_of_traits = traits[1] if traits[2] == "DIFFERENT" else None
        elif table_of_traits and re.match(r"^\s*\+(?!\+)", line):
            found.add(f"BAD {table_of_traits}: {' '.join(line.strip()[1:].split())}")
        if crash := CRASH.match(line):
            found.add(f"CRASH {crash[1]}: {re.sub('[0-9]+', 'N', crash[2])[:80].strip()}")
        elif case := CASE.match(line):
            found.add(f"BAD {case[1]}")
        elif table := TABLE.match(line):
            found.add(f"BAD {table[1]}: {table[2]}")
        elif fault := FAULT.match(line):
            kind, rest = fault.groups()
            if re.match(r"\d+ of \d+ programs", rest):
                continue  # the sum
            if kind in ("GROWS", "MORE"):
                rest = rest.split()[0]  # how much differs each time
            path = re.match(r"[\w./#-]+", rest)
            name = path[0] if path and ("/" in path[0] or "." in path[0]) else rest[:90]
            # A program that can be compiled by now, but does something else, is another fault.
            how = next((how for how in ("another output", "other bytes", "exit") if how in rest[len(name):]), "")
            found.add(" ".join(f"{kind} {name.rstrip(':')} {how}".split()))
    return found


def known():
    by_step = collections.defaultdict(set)
    if os.path.exists(LIST):
        for line in open(LIST, encoding="utf8"):
            if " | " in line and not line.startswith("#"):
                step, fault = line.rstrip("\n").split(" | ", 1)
                by_step[step].add("*" if fault.startswith("*") else fault)
    return by_step


def verdict(step, output, listed):
    """(may this step fail so, what to say of it)"""
    there = listed.get(step, set())
    if "*" in there:
        return True, "red as a whole, as listed: NOBODY SEES HERE IF SOMETHING GOT WORSE\n"
    faults = faults_of(output)
    new = sorted(faults - there)
    if new or not faults:
        return False, "".join(f"NOT LISTED: {fault}\n" for fault in new) or "it fails and names no fault\n"
    gone = sorted(there - faults)
    return True, f"{len(faults)} faults, all listed\n" + "".join(f"mended, take it out of tests/known_faults.txt: {fault}\n" for fault in gone)


def steps_in(log):
    steps, now = {}, None
    for line in log.splitlines():
        if begins := re.match(r"^([\w-]+): (FAILED|KNOWN|ok|NOT RUN), \d+ s", line):
            now = begins[1] if begins[2] in ("FAILED", "KNOWN") else None
            if now:
                steps[now] = []
        elif now and line.startswith("    "):
            steps[now].append(line[4:])
    return {step: "\n".join(lines) for step, lines in steps.items()}


def main():
    all_faults = collections.defaultdict(set)
    for path in sys.argv[1:] or sys.exit(__doc__):
        for step, output in steps_in(open(path, errors="replace").read()).items():
            all_faults[step] |= {f"* {AS_A_WHOLE[step]}"} if step in AS_A_WHOLE else faults_of(output) or {"* it names no fault"}
    # Rustc's own tests are no step of check.py: what stands there stays until somebody takes it out.
    kept = [line for line in open(LIST, encoding="utf8") if line.startswith("rustc-ui | ")] if os.path.exists(LIST) else []
    head = "# What is still wrong, by step of tools/check.py: see tools/known_faults.py. In run*, FAIL is wrong code and COMPILE-FAIL is refused. This list may only get shorter.\n"
    with open(LIST, "w", encoding="utf8") as f:
        f.write(head + "".join(f"{step} | {fault}\n" for step in sorted(all_faults) for fault in sorted(all_faults[step])) + "".join(kept))
    print(f"{sum(map(len, all_faults.values()))} faults of {len(all_faults)} steps")


if __name__ == "__main__":
    main()

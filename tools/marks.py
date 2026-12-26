#!/usr/bin/env python3
"""Renews core/src/marks.txt: what rustc marks below an error with this first line, and what it writes beside that. And
core/src/notes.txt: the notes without a place that it always says below.

    tools/marks.py                 takes the labels anew from what rustc's tests (tools/rusttests.py) say in their
                                   .stderr; what is marked stays as it is in the file, `token` for new lines
    tools/marks.py --several       shows the first lines whose label is not always the same, the most frequent first:
                                   there our compiler must say it itself

A line is `EXTENT|FIRST LINE|LABEL`. The extents are those in core/src/marks.rs. In the first line `*` stands for what is
between backquotes and `0` for a number; in the label `{0}` is the first name between backquotes of the first line.
"""
import argparse
import collections
import glob
import os
import re
import sys

import messages
import upstream
from messages import pattern

FILE = os.path.join(upstream.ROOT, "core/src/marks.txt")
NOTES = os.path.join(upstream.ROOT, "core/src/notes.txt")
HEAD = re.compile(r"(?:error|warning)(?:\[E\d+\])?: ([^\n]+)")
NAME = re.compile(r"`([^`]*)`")
MARGIN = "   |"
FEW = 4
# Behind it stands what the program says.
PANICKED = "evaluation panicked: "
# Names that are frequent in the programs of the tests, and not words of rustc.
OF_PROGRAMS = re.compile(r"`(?:'?a|S0|_|impls::_|impl1|suffix|non_snake_case|\(\)|bool|inline)`")


def label_of(diagnostic):
    """What stands beside the primary mark in the lines of the error itself, "" if nothing does; None if there are no
    lines."""
    rows = first_lines(diagnostic.split("\n"))
    marked = next((i for i, row in enumerate(rows) if row.startswith(MARGIN) and "^" in row), None)
    if marked is None:
        return None
    row = rows[marked]
    if re.search(r"_\^", row) and "|_" not in row:  # only the beginning
        marked = next((i for i in range(marked + 1, len(rows)) if "_^" in rows[i]), marked)
        row = rows[marked]
    beside = re.search(r"\^ ([^\s^-].*)$", row)
    if beside:
        return beside[1]
    return label_below(rows[marked + 1 :], row.index("^"))


def first_lines(lines):
    """The lines of the source behind the first `-->`, with their marks."""
    start = next((i for i, line in enumerate(lines) if line.startswith("  --> ")), len(lines))
    rows = []
    for line in lines[start + 1 :]:
        if line.startswith(("   = ", "  ::: ")) or not re.match(r"(LL|  ) |\.\.\.", line):
            break
        rows.append(line)
    return rows


def label_below(rows, column):
    """The label at the end of the line that goes down from the mark in this column."""
    for row in rows:
        if not row.startswith(MARGIN) or len(row) <= column or row[column] == " ":
            return ""
        if row[column] != "|":
            return row[column:]
    return ""


def with_numbers(label, line):
    """`label` with the numbers of the names that are in the first line, too, alone as `x` or in a text as `_x` or
    `x == y`. As it is if it has others."""
    names = NAME.findall(line)
    parts = label.split("`")
    for i in range(1, len(parts), 2):
        parts[i] = with_number(parts[i], names)
    return label if None in parts else "`".join(parts)


def with_number(text, names):
    if text in names:
        return f"{{{names.index(text)}}}"
    found = [name for name in names if name and re.search(rf"(?<![A-Za-z0-9]){re.escape(name)}(?![A-Za-z0-9_])", text)]
    if not found:
        return None
    by_length = sorted(found, key=len, reverse=True)
    return re.sub("|".join(map(re.escape, by_length)), lambda name: f"{{{names.index(name[0])}}}", text)


def labels_of_lines(tests):
    """{pattern: Counter of its labels, None for one with names of its own}"""
    labels = collections.defaultdict(collections.Counter)
    for path in glob.glob(tests + "/tests/ui/**/*.stderr", recursive=True):
        with open(path, errors="replace") as f:
            text = messages.told_once(f.read())
        for diagnostic in messages.DIAGNOSTIC.split(text):
            head = HEAD.match(diagnostic)
            label = label_of(diagnostic) if head else None
            if label is not None:
                line = PANICKED if head[1].startswith(PANICKED) else pattern(head[1])
                labels[line][with_numbers(label, head[1])] += 1
    return labels


def usual(labels):
    """The label if more than half of the errors have it, else "". One with other names than the first line may be of a
    single program: it has to be there more often."""
    label, count = labels.most_common(1)[0]
    has_others = "`" in label and "`{" not in label
    if has_others and (count < FEW or OF_PROGRAMS.search(label)):
        return ""
    return label if 2 * count > sum(labels.values()) else ""


# A note or help without a place, with its further lines.
NOTE = re.compile(r"^ += ((?:note|help|warning): [^\n]*(?:\n {6,}[^\n]*)*)", re.M)
# These depend on how the compiler was called, or on where something is.
OF_THE_CALL = re.compile(r"on by default|implied by|on the command line|to override|\$DIR|\$SRC|in this macro invocation|"
                         r"originates in|full type name|consider using `--verbose`")


def notes_of_lines(tests):
    """{pattern: (how many errors, Counter of their notes, where these stand among the others)}"""
    notes = collections.defaultdict(lambda: [0, collections.Counter(), {}])
    for path in glob.glob(tests + "/tests/ui/**/*.stderr", recursive=True):
        with open(path, errors="replace") as f:
            text = messages.told_once(f.read())
        for diagnostic in messages.DIAGNOSTIC.split(text):
            head = HEAD.match(diagnostic)
            if not head or "|" in head[1]:
                continue
            entry = notes[pattern(head[1])]
            entry[0] += 1
            for place, note in enumerate(NOTE.findall(diagnostic.rstrip())):
                note = with_numbers(without_margin(note), head[1])
                entry[1][note] += 1
                entry[2].setdefault(note, place)
    return notes


def without_margin(note):
    """A note over several lines, which stand below each other."""
    first, *others = note.split("\n")
    margin = len("   = ") + first.index(" ") + 1
    return "\\n".join([first] + [line[margin:] for line in others])


def always_said(errors, counts, places):
    """The notes of a first line that nearly all errors with it have, in their order."""

    def is_general(note, count):
        has_others = "`" in note and "`{" not in note
        of_program = has_others and (count < FEW or OF_PROGRAMS.search(note) or re.search(r"`[A-Z]\w?`", note))
        return not OF_THE_CALL.search(note) and not of_program

    said = [note for note, n in counts.items() if n >= 2 and 4 * n >= 3 * errors and is_general(note, n)]
    return sorted(said, key=places.get)


def write_notes(tests):
    rows = [f"{line}|{note}\n" for line, entry in sorted(notes_of_lines(tests).items()) for note in always_said(*entry)]
    with open(NOTES, "w") as f:
        f.writelines(rows)
    print(f"{len(rows)} lines in {NOTES}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--several", action="store_true")
    args = parser.parse_args()

    labels = labels_of_lines(upstream.tests_of_rustc())
    if not labels:
        sys.exit("no tests of rustc")
    if args.several:
        for line, count in sorted(labels.items(), key=lambda x: -sum(x[1].values())):
            if len(count) > 1:
                print(line, dict(count.most_common(5)))
        return
    write_notes(upstream.tests_of_rustc())
    with open(FILE) as f:
        rows = [line.rstrip("\n").split("|") for line in f]
    extents = {line: extent for extent, line, _ in rows}
    written = {line: label for _, line, label in rows}
    # What our compiler says in other words than rustc stays, and a label that somebody wrote where they vary.
    told = {line: usual(count) for line, count in labels.items() if "|" not in line}
    lines = [(line, extents.get(line, "token"), told.get(line) or written.get(line, "")) for line in {*told, *extents}]
    lines = [entry for entry in lines if entry[1] != "token" or entry[2]]
    with open(FILE, "w") as f:
        f.writelines(f"{extent}|{line}|{label}\n" for line, extent, label in sorted(lines))
    print(f"{len(lines)} lines in {FILE}")


if __name__ == "__main__":
    main()

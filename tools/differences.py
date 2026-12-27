#!/usr/bin/env python3
"""How what we say of wrong programs differs from rustc, counted by kind over all tests: what is common to many comes first.

    tools/upstream.py --cc COMPILER --suite ui --said DIR    leaves our messages (TEST.ours) and those of rustc (TEST.rustc) in DIR
    tools/differences.py DIR                                 the ten most frequent kinds: tests that have it, and tests that have nothing else
    tools/differences.py DIR --most 60                       more of them
    tools/differences.py DIR --tests "KIND"                  the names of the tests with this kind, or one that begins so
    tools/differences.py DIR --places E0308                  errors at another place in the same line: that line, our mark and theirs; `none`: without a code

A test counts once for each of its kinds, so that the numbers overlap. Errors of the borrow checker are left out: those are told by another part.
"""
import argparse
import collections
import glob
import os
import re

HEAD = re.compile(r"^(error|warning)(\[E\d+\])?: ")
SUM = re.compile(r"^(error: aborting|error: \d+ warn|warning: \d+ warn)")
REMARK = re.compile(r"^(?: *= )?(note|help): ")
MARKS = re.compile(r"^(?:LL|\s*\d+)? *\|([ |]*)([\^-]+)(.*)$")
SOURCE = re.compile(r"^(LL|\s*\d+) [|]")
BORROWS = re.compile(
    r"\[E0(37[13]|38[1-4]|499|50[0-9]|510|52[0-2]|59[4-7]|621|626|71[2-6]|310|309|311|700|493)\]"
    r"|lifetime may not live|general enough|captured variable|escapes|temporary value")
WIDTH = 100


class Error:
    def __init__(self, head):
        self.head, self.place = head, ""
        self.marks, self.source, self.remarks = [], [], []
        self.code = (re.search(r"E\d{4}", head[:14]) or ["none"])[0]

    def line(self):
        return self.place.split(":")[1:2]

    def main_mark(self):
        return next((row for row in self.marks if "^" in row), "")


def plain(text):
    """Without what is between backquotes, and without numbers."""
    return re.sub(r"`[^`]*`", "`_`", re.sub(r"\d+", "N", text)).strip()


def errors_in(text):
    found, now, remark = [], None, None
    for row in text.split("\n"):
        if SUM.match(row) or row.startswith(("Some errors have", "For more information")):
            now = None
        elif HEAD.match(row):
            now, remark = Error(row), None
            found.append(now)
        elif now is None:
            continue
        elif REMARK.match(row):
            remark = (REMARK.sub(r"\1: ", row), [])
            now.remarks.append(remark)
        elif remark is not None:
            if row.strip() not in ("", "|"):
                remark[1].append(row.rstrip())
        elif re.match(r"^ *--> ", row):
            now.place = row.strip()
        elif MARKS.match(row):
            now.marks.append(row)
        elif row.strip() not in ("", "|"):
            now.source.append(row)
    return [error for error in found if not BORROWS.search(error.head)]


def labels(error):
    said = (MARKS.match(row)[3].strip() for row in error.marks)
    return sorted(label for label in said if label)


def by_marks(ours, theirs):
    a, b = labels(ours), labels(theirs)
    if a == b:
        yield f"marks: the same labels at other places or of other lengths, {theirs.code}"
        return
    a, b = collections.Counter(map(plain, a)), collections.Counter(map(plain, b))
    if a == b:
        yield "marks: a label differs in what is in `..`"
    for label in b - a:
        yield f"label missing, {theirs.code}: {label[:WIDTH]}"
    for label in a - b:
        yield f"label too many, {theirs.code}: {label[:WIDTH]}"


def by_remarks(ours, theirs):
    a, b = [text for text, _ in ours.remarks], [text for text, _ in theirs.remarks]
    if a == b:
        for (text, x), (_, y) in zip(ours.remarks, theirs.remarks):
            if x != y:
                yield f"lines below: {plain(text)[:WIDTH]}"
        return
    if sorted(a) == sorted(b):
        yield "the order of notes and helps"
        return
    a, b = collections.Counter(a), collections.Counter(b)
    missing = collections.Counter(map(plain, (b - a).elements()))
    more = collections.Counter(map(plain, (a - b).elements()))
    for text in missing & more:
        yield f"differs in what is in `..`: {text[:WIDTH]}"
    for text in missing - more:
        yield f"missing: {text[:WIDTH]}"
    for text in more - missing:
        yield f"too many: {text[:WIDTH]}"


def by_error(ours, theirs):
    if ours.head != theirs.head:
        same = plain(ours.head) == plain(theirs.head)
        yield "first line: differs in what is in `..`" if same else f"first line: other words, {theirs.code}"
    if ours.place != theirs.place:
        yield f"at another place, {theirs.code}"
    if ours.marks != theirs.marks:
        yield from by_marks(ours, theirs)
    elif ours.source != theirs.source:
        yield "other lines of the source are shown"
    yield from by_remarks(ours, theirs)


def pairs(ours, theirs):
    """Those that are of the same mistake, and what is left of both."""
    same = [
        lambda e: (e.head, e.place),
        lambda e: (e.code, e.place),
        lambda e: e.head,
        # Two without a code in one line may have nothing to do with each other.
        lambda e: (e.code if e.code != "none" else plain(e.head), e.line()),
    ]
    found, ours = [], list(ours)
    for key in same:
        rest = []
        for error in theirs:
            other = next((x for x in ours if key(x) == key(error)), None)
            if other is None:
                rest.append(error)
            else:
                ours.remove(other)
                found.append((other, error))
        theirs = rest
    return found, ours, theirs


def kinds(ours, theirs):
    ours, theirs = errors_in(ours), errors_in(theirs)
    both, more, missing = pairs(ours, theirs)
    found = {f"error missing: {plain(e.head)[:WIDTH]}" for e in missing}
    found |= {f"error too many: {plain(e.head)[:WIDTH]}" for e in more}
    for x, y in both:
        found |= set(by_error(x, y))
    if not found and [e.head for e in ours] != [e.head for e in theirs]:
        found.add("the order of errors")
    return found


def tests_in(folder):
    for path in sorted(glob.glob(f"{glob.escape(folder)}/*.rustc")):
        own = path.removesuffix("rustc") + "ours"
        texts = [open(p, errors="replace").read() if os.path.exists(p) else "" for p in (own, path)]
        yield os.path.basename(path).removesuffix(".rustc"), *texts


def count(folder, most, wanted):
    have, total, exact = collections.defaultdict(list), 0, 0
    alone = collections.Counter()
    for name, ours, theirs in tests_in(folder):
        total += 1
        exact += ours == theirs
        found = kinds(ours, theirs) if ours != theirs else set()
        for kind in found:
            have[kind].append(name)
        if len(found) == 1:
            alone[next(iter(found))] += 1
    if wanted:
        for kind in sorted(kind for kind in have if kind.startswith(wanted)):
            print(kind, *have[kind], sep="\n    ")
        return
    print(f"messages of {total} tests, {exact} exact; the most frequent differences (tests with it, tests with nothing else):")
    for kind in sorted(have, key=lambda kind: (-len(have[kind]), kind))[:most]:
        print(f"{len(have[kind]):6}{alone[kind]:6}  {kind}")


def show_places(folder, code):
    number = 0
    for name, ours, theirs in tests_in(folder):
        rows = theirs.split("\n")
        for x, y in pairs(errors_in(ours), errors_in(theirs))[0]:
            if y.code != code or x.place == y.place or x.line() != y.line():
                continue
            number += 1
            mark = y.main_mark()
            at = rows.index(mark) if mark else 0
            line = next((row for row in reversed(rows[:at]) if SOURCE.match(row)), "")
            print(f"{name}: {y.head[:WIDTH]}", line[:150], f"{x.main_mark()[:120]}   <- ours", mark[:120], sep="\n    ")
    print(number, "errors at another place in the same line")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("folder")
    p.add_argument("--most", type=int, default=10)
    p.add_argument("--tests", metavar="KIND")
    p.add_argument("--places", metavar="CODE")
    a = p.parse_args()
    if a.places:
        show_places(a.folder, a.places)
    else:
        count(a.folder, a.most, a.tests)

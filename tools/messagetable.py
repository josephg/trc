#!/usr/bin/env python3
"""How our errors differ from rustc's, by code or lint: over the texts that tools/upstream.py writes with --said.

    tools/upstream.py --cc COMPILER --rust RUST --suite ui --said SAID
    tools/messagetable.py SAID RUST/tests/ui                 the table, beside the one in tests/upstream/ui-codes.txt
    tools/messagetable.py SAID RUST/tests/ui --update        writes it there
    tools/messagetable.py SAID RUST/tests/ui --below [CODE]  which labels, notes and helps we lack (+) or have too many (-)
    tools/messagetable.py SAID RUST/tests/ui --show TEXT [CODE]  the differences with this pattern, as `diff` shows them

Each error of rustc is put beside one of ours. `same`: the whole text is. `below`: its first line and its place are the
same. `words`: only the place is; `place`: only the first line is. `missing`: we have none for it, also where we stop at
an earlier error; `extra`: ours that rustc does not have. Tests with `#![feature(..)]` or options after `-Z` are left
out: daily programs have none.
"""
import argparse
import collections
import difflib
import os
import re

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BASELINE = os.path.join(ROOT, "tests/upstream/ui-codes.txt")

COLUMNS = ("all", "same", "missing", "extra", "place", "words", "below")
# How an error of ours and one of rustc's are found to belong together, the surest first.
SAME_BY = (
    ("same", lambda ours, theirs: ours == theirs),
    ("below", lambda ours, theirs: head(ours) == head(theirs) and place(ours) == place(theirs)),
    ("words", lambda ours, theirs: place(ours) == place(theirs)),
    ("place", lambda ours, theirs: head(ours) == head(theirs)),
)

BLOCK = re.compile(r"\n\n(?=(?:error|warning)(?:\[|:))")
EXPLAIN = re.compile(r"\n\n(?:For more information about|Some errors have detailed).*", re.S)
LAST = re.compile(r"(error|warning): (aborting due to|\d+ warnings? emitted|could not compile)")

Pair = collections.namedtuple("Pair", "code how test ours theirs")


def blocks(path):
    with open(path, errors="replace") as f:
        text = EXPLAIN.sub("", f.read())
    parts = (part.strip() for part in BLOCK.split(text))
    return [part for part in parts if re.match(r"(error|warning)(\[|:)", part) and not LAST.match(part)]


def head(block):
    return block.partition("\n")[0]


def place(block):
    found = re.search(r"--> (\S+)", block)
    return found and found[1]


def pattern(line):
    return re.sub(r"\d+", "0", re.sub(r"`[^`]*`", "`*`", line))


def code_of(block):
    """`E0308`, the name of a lint, or the pattern of the first line."""
    code = re.match(r"error\[(E\d+)\]", block)
    lint = re.search(r"#\[(?:warn|deny|forbid)\((\w+)\)\]", block)
    found = code or lint
    return found[1] if found else pattern(head(block))[:60]


def pairs(test, ours, theirs):
    for how, belong in SAME_BY:
        for our in list(ours):
            their = next((x for x in theirs if belong(our, x)), None)
            if their is not None:
                ours.remove(our)
                theirs.remove(their)
                yield Pair(code_of(their), how, test, our, their)
    yield from (Pair(code_of(their), "missing", test, "", their) for their in theirs)
    yield from (Pair(code_of(our), "extra", test, our, "") for our in ours)


def is_daily(source):
    with open(source, errors="replace") as f:
        text = f.read()
    return "#![feature(" not in text and not re.search(r"compile-flags:.*-Z", text)


def all_pairs(said, tests):
    sources = {}
    for folder, _, names in os.walk(tests):
        for name in names:
            path = os.path.join(folder, name)
            sources[os.path.relpath(path, tests).removesuffix(".rs").replace("/", ".")] = path
    found = []
    for name in sorted(os.listdir(said)):
        test = name.removesuffix(".rustc")
        source = sources.get(test.split("#")[0])
        if test == name or source is None or not is_daily(source):
            continue
        found += pairs(test, blocks(f"{said}/{test}.ours"), blocks(f"{said}/{name}"))
    return found


def table(found):
    """{code: {column: count}}, with the sum of all as `all`."""
    rows = collections.defaultdict(collections.Counter)
    for pair in found:
        for row in ("all", pair.code):
            rows[row][pair.how] += 1
            rows[row]["all"] += pair.how != "extra"
    return rows


def differs(row):
    return row["all"] - row["same"] + row["extra"]


def written(rows):
    order = sorted(rows, key=lambda code: (code != "all", -differs(rows[code]), code))
    lines = ["# tools/messagetable.py --update: rustc's errors in tests/ui and ours, by code\n"]
    lines.append("\t".join(("code", *COLUMNS)) + "\n")
    lines += ["\t".join((code, *(str(rows[code][x]) for x in COLUMNS))) + "\n" for code in order]
    return "".join(lines)


def baseline():
    if not os.path.exists(BASELINE):
        return {}
    with open(BASELINE) as f:
        lines = [line.rstrip("\n").split("\t") for line in f if not line.startswith("#")]
    return {code: dict(zip(COLUMNS, map(int, counts))) for code, *counts in lines[1:]}


def report(rows, how_many):
    """The codes that differ most, each number with its change since the baseline."""
    old = baseline()
    print(f"{'':62}" + "".join(f"{column:>13}" for column in COLUMNS))
    for code in sorted(rows, key=lambda code: (code != "all", -differs(rows[code])))[:how_many]:
        cells = []
        for column in COLUMNS:
            count = rows[code][column]
            change = count - old.get(code, {}).get(column, 0) if old else 0
            cells.append(f"{count}{change:+}" if change else str(count))
        print(f"{code:62}" + "".join(f"{cell:>13}" for cell in cells))


def said_below(block):
    """The labels, notes and helps of an error, as patterns."""
    for line in block.split("\n")[1:]:
        note = re.match(r"\s*(?:= )?(note|help|warning): (.*)", line)
        label = re.match(r"\s*\|[ |]*(?:[\^\-_]+[ \^\-_|]*)? ?([^\s|+~\^\-_].*)$", line)
        if note:
            yield pattern(f"{note[1]}: {note[2]}")[:110]
        elif label:
            yield pattern(f"label: {label[1]}")[:110]


def report_below(found, code, how_many):
    counts, alone, examples = collections.Counter(), collections.Counter(), {}
    for pair in found:
        if pair.how != "below" or code and pair.code != code:
            continue
        ours, theirs = (collections.Counter(said_below(block)) for block in (pair.ours, pair.theirs))
        kinds = [f"- {x}" for x in ours - theirs] + [f"+ {x}" for x in theirs - ours] or ["= only the form"]
        counts.update(kinds)
        alone.update(kinds if len(kinds) == 1 else [])
        for kind in kinds:
            examples.setdefault(kind, pair.test)
    print("errors, where it is all that differs, and a test")
    for kind, count in counts.most_common(how_many):
        print(f"{count:5}{alone[kind]:5}  {kind}  [{examples[kind]}]")


def show(found, text, code, how_many):
    for pair in found:
        if pair.how == "same" or code and pair.code != code:
            continue
        lines = list(difflib.unified_diff(pair.ours.split("\n"), pair.theirs.split("\n"), n=1, lineterm=""))[2:]
        if not any(line[0] in "+-" and re.search(text, line) for line in lines):
            continue
        print(f"=== {pair.test} [{pair.how}] {head(pair.theirs or pair.ours)}")
        print("\n".join("  " + line for line in lines if not line.startswith("@@")))
        how_many -= 1
        if not how_many:
            return


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("said")
    parser.add_argument("tests")
    parser.add_argument("code", nargs="?")
    parser.add_argument("-n", type=int, default=40)
    parser.add_argument("--update", action="store_true")
    parser.add_argument("--below", action="store_true")
    parser.add_argument("--show", metavar="TEXT")
    options = parser.parse_args()
    found = all_pairs(options.said, options.tests)
    if options.below:
        report_below(found, options.code, options.n)
    elif options.show:
        show(found, options.show, options.code, options.n)
    else:
        rows = table(found)
        report(rows, options.n)
        if options.update:
            with open(BASELINE, "w") as f:
                f.write(written(rows))


if __name__ == "__main__":
    main()

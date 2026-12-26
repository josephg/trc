#!/usr/bin/env python3
"""How close our errors are to rustc's, test by test: what tools/upstream.py adds to its first score.

    tools/messages.py RESULTS [N]          the N (40) most frequent differences, from what upstream.py writes with --json
    tools/messages.py RESULTS --tests TEXT the tests where one of ours or rustc's first lines has this pattern
    tools/messages.py RESULTS --ours [N]   our first lines that rustc never says in tests/ui, so without a code: to be converted

A test is compared in stages, each by itself: the number of errors, their places (file, line and column), their first
lines and their codes. The order of the errors does not count, and warnings are not looked at yet.
"""
import argparse
import collections
import json
import os
import re

STAGES = ("number", "places", "lines", "codes")
EXACT = "exact"  # all of them
NONE = "none"

Error = collections.namedtuple("Error", "code line place")

BLOCK = re.compile(r"^(?=(?:error|warning|note|help|failure-note)(?:\[|:))", re.M)
HEAD = re.compile(r"error(?:\[(E\d+)\])?: ([^\n]*)")
ARROW = re.compile(r"^ *--> (.*?):(\d+|LL):(\d+|COL)$", re.M)
# `[unused_parens]`: we name the lint behind the first line, rustc does in a note.
LINT = re.compile(r" \[[a-z_0-9]+\]$")
END = re.compile(r"aborting due to |could not compile ")


def errors_in(text):
    """The errors that a compiler has told in `text`, without the line that counts them."""
    found = []
    for block in BLOCK.split(text):
        head = HEAD.match(block)
        if not head or END.match(head.group(2)):
            continue
        arrow = ARROW.search(block)
        found.append(Error(head.group(1), LINT.sub("", head.group(2)), place(*arrow.groups()) if arrow else None))
    return found


def place(path, line, column):
    """A place in the library has no numbers in the files of rustc's tests."""
    if line == "LL" or "/library/" in path or path.startswith("$SRC_DIR"):
        return "library"
    return f"{os.path.basename(path)}:{line}:{column}"


def file_of(test):
    """The file with what rustc says about `test`, or None."""
    base = test.path[:-3]
    names = [f"{base}.{test.rev}", base] if test.rev else [base]
    paths = [name + end for name in names for end in (".64bit.stderr", ".stderr")]
    return next((path for path in paths if os.path.exists(path)), None)


def normal(test, text):
    """`text`, which our compiler said, with the changes that compiletest makes before it compares."""
    text = text.replace(os.path.dirname(test.path), "$DIR")
    for rule in test.d["normalize-stderr"]:
        parts = re.fullmatch(r'"(.*)"\s*->\s*"(.*)"', rule)
        if not parts:
            continue
        put = parts[2].replace("$$", "$")
        try:
            text = re.sub(parts[1], lambda _, put=put: put, text)
        except re.error:
            pass  # what only Rust's regular expressions have
    return text


def of_test(test, said):
    """(our errors, rustc's); None if rustc tells no error in plain text."""
    path = file_of(test)
    if path is None:
        return None
    with open(path, errors="replace") as f:
        theirs = errors_in(f.read())
    if not theirs:
        return None
    return errors_in(normal(test, said)), theirs


def score(ours, theirs):
    """What of the stages is right, as `number+codes`, EXACT or NONE."""
    ours, theirs = ([Error(*error) for error in errors] for errors in (ours, theirs))
    if not ours:
        return NONE
    same = {"number": len(ours) == len(theirs)}
    for stage, field in (("places", "place"), ("lines", "line"), ("codes", "code")):
        count = [collections.Counter(getattr(error, field) for error in errors) for errors in (ours, theirs)]
        same[stage] = count[0] == count[1]
    right = [stage for stage in STAGES if same[stage]]
    return EXACT if len(right) == len(STAGES) else "+".join(right) or NONE


def reached(score):
    """The stages in a score."""
    return set(STAGES) if score == EXACT else set(score.split("+")) & set(STAGES)


def report(scores):
    """One line for each stage. `scores`: {test: score}."""
    total = max(1, len(scores))
    counts = collections.Counter(stage for score in scores.values() for stage in reached(score))
    counts[EXACT] = sum(score == EXACT for score in scores.values())
    shares = (f"{stage} {counts[stage]} ({100 * counts[stage] / total:.1f}%)" for stage in (*STAGES, EXACT))
    return f"messages of {len(scores)} tests: " + ", ".join(shares)


def changes(old, new):
    """The tests that lost a stage, and those that won one: [(test, old score, new score)]."""
    both = [(test, old[test], new[test]) for test in sorted(new) if test in old and old[test] != new[test]]
    lost = [change for change in both if reached(change[1]) - reached(change[2])]
    return lost, [change for change in both if not reached(change[1]) - reached(change[2])]


# ---- the most frequent differences ----


def pattern(line):
    return re.sub(r"\d+", "0", re.sub(r"`[^`]*`", "`*`", line))


def line_of(error):
    return error.place and error.place.rpartition(":")[0]


def pairs(ours, theirs):
    """Our errors beside those of rustc: first those with the same text at the same place, then of the same place, then
    of the same line, then whatever has none. None stands for an error that the other does not have."""
    left = list(theirs)
    waiting = list(ours)
    for same in (lambda a, b: a == b, lambda a, b: a.place == b.place, lambda a, b: line_of(a) == line_of(b)):
        for error in list(waiting):
            other = next((x for x in left if same(error, x)), None)
            if other:
                waiting.remove(error)
                left.remove(other)
                yield error, other
    yield from ((error, None) for error in waiting)
    yield from ((None, error) for error in left)


def differences(ours, theirs):
    """What is to be done for one test: [(kind, ours, rustc's)]"""
    for our, their in pairs(ours, theirs):
        if our is None:
            yield "missing", "", pattern(their.line)
        elif their is None:
            yield "too many", pattern(our.line), ""
        elif pattern(our.line) != pattern(their.line):
            yield "text", pattern(our.line), pattern(their.line)
        elif our.line != their.line:
            yield "names", our.line, their.line
        elif our.place != their.place:
            yield "column", pattern(our.line), ""
        elif our.code != their.code:
            yield "code", pattern(our.line), f"{our.code} {their.code}"


def table(results, how_many):
    counts, alone = collections.Counter(), collections.Counter()
    for both in results.values():
        found = set(differences(*both))
        counts.update(found)
        if len(found) == 1:
            alone.update(found)
    print(" tests  alone  what differs: ours, and rustc's below it")
    for difference, count in sorted(counts.items(), key=lambda x: (-x[1], x[0]))[:how_many]:
        kind, our, their = difference
        print(f"{count:6} {alone[difference]:6}  {kind:8} {our[:110]}" + (f"\n{'':24}{their[:110]}" if their else ""))


def ours_alone(results, how_many):
    import codes

    known = codes.codes_of_lines(codes.upstream.tests_of_rustc())
    counts = collections.Counter(pattern(error.line) for ours, _ in results.values() for error in ours)
    unknown = [(count, line) for line, count in counts.items() if line not in known]
    print(f"{len(unknown)} of our {len(counts)} first lines are not rustc's")
    for count, line in sorted(unknown, key=lambda x: (-x[0], x[1]))[:how_many]:
        print(f"{count:6}  {line[:150]}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("results")
    parser.add_argument("many", nargs="?", type=int, default=40)
    parser.add_argument("--tests", metavar="TEXT")
    parser.add_argument("--ours", action="store_true")
    args = parser.parse_args()

    with open(args.results) as f:
        rows = json.load(f)["results"]
    results = {row[0]: tuple([Error(*error) for error in errors] for errors in row[7]) for row in rows if row[7]}
    if args.ours:
        ours_alone(results, args.many)
    elif args.tests is None:
        table(results, args.many)
    else:
        for test, both in results.items():
            for kind, *lines in differences(*both):
                if args.tests in lines:
                    print(f"{test}  {kind}  {'  <>  '.join(lines)}")


if __name__ == "__main__":
    main()

"""How close our errors are to rustc's, test by test: what tools/upstream.py adds to its first score.

A test is compared in stages, each by itself: the number of errors, their places (file, line and column), their first
lines and their codes. The order of the errors does not count, and warnings are not looked at yet.
"""
import collections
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


def compare(test, said):
    """What of the stages is right, as `number+codes`, EXACT or NONE; None if rustc tells no error in plain text."""
    path = file_of(test)
    if path is None:
        return None
    with open(path, errors="replace") as f:
        theirs = errors_in(f.read())
    if not theirs:
        return None
    return stages(errors_in(normal(test, said)), theirs)


def stages(ours, theirs):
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

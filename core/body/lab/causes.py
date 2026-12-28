#!/usr/bin/env python3
"""causes.py FILE..: what `check --show 100000` said of some crates: how many bodies are right, and the causes of the others with counts.
The cause is guessed from the first difference of a body, so another may be behind it. --rest lists what has no name here."""
import collections
import os
import re
import sys

# The first that fits counts.
CAUSES = [
    ("wrong: a member that two traits or impls seem to offer", r"E0034"),
    ("wrong: path with `super`", r"E0433 .*`super::"),
    ("wrong: closure called where it is written", r"E0001 .*\)\("),
    ("wrong: variadic function", r"E0061 .*(libc::|syscall|ioctl|fcntl|open|printf|prctl)"),
    ("wrong: `x[..n]` takes the impl of the slice, not of the array", r"^call .*ops::index::Index"),
    ("wrong: two-phase borrow told as `&mut`, or the reverse", r"^expr .*\[(\w*)2(\w*)\], found.*\[\1M\2\]|^expr .*\[(\w*)M(\w*)\], found.*\[\3(2)\4\]"),
    ("missing: intrinsic, declared without a body", r"E0000 .*`(pub )?(const )?(unsafe )?(fn|const|unsafe) "),
    ("missing: constant worked out for a type, `{ .. }` as an argument", r"E0000 .*`\{ (\w+(::|\.))+\w+(\(\))? \}|E0000 .*`\{ {4}"),
    ("missing: constant worked out for a type, a name as an argument", r"E0000 .*`[\w:]+>\("),
    ("missing: constant worked out for a type, a length", r"E0000 .*\]|E0000 .*(MAX|BITS|LEN|SIZE|size_of|align_of|ilog)"),
    ("missing: `try {}`", r"(E0422|E0425) .*`try \{"),
    ("missing: type with a pattern", r"E0425 .*!\(|Pat\("),
    ("missing: `const` closure", r"E0277|E0000 .*const (move )?\|"),
    ("missing: `super let`", r"super let"),
    ("missing: union built with one of its fields", r"E0063"),
    ("told differently: `!` where `!` is wanted", r"is ! \[N\], found ! \[\]"),
    ("told differently: raw pointers that are compared are lent first", r"^expr .*is \*(mut|const) .*\[-\], found .*\[R\]"),
    ("told differently: a step of lending or `unsize` more or less", r"^expr .*is .*\[[A-Z0-9-]*\], found (?!nothing).*\[[A-Z0-9]*\]$"),
    ("told differently: nothing found for a name or an expression", r"^(expr|bind) .*found nothing"),
    ("panic", r"^panic"),
]


def cause_of(line):
    line = re.sub(r"^error (E\d+)", r"\1", line)
    return next((name for name, pattern in CAUSES if re.search(pattern, line)), "others")


def read(path, counts, rest):
    """The line with the totals; adds the causes of this file to `counts`."""
    crate, name, first, totals = os.path.basename(path), None, False, "it said nothing"
    for line in open(path, errors="replace"):
        line = line.rstrip("\n")
        odd = re.match(r"\s+(\d+) odd: (.*)", line)
        if " right (" in line:
            totals = line
        elif totals != "it said nothing":
            if odd:
                counts[f"left out: {odd[2]}"][crate] += int(odd[1])
        elif not line.startswith("    "):
            name, first = line, True
        elif first:
            first = False
            cause = cause_of(line.strip())
            counts[cause][crate] += 1
            if cause == "others":
                rest.append(f"  {name}: {line.strip()[:200]}")
    return totals


def main():
    paths = [x for x in sys.argv[1:] if not x.startswith("--")]
    counts, rest = collections.defaultdict(collections.Counter), []
    for path in paths:
        print(read(path, counts, rest))
    crates = [os.path.basename(x) for x in paths]
    print("  all", *(f"{x[:8]:>8}" for x in crates))
    for cause, by_crate in sorted(counts.items(), key=lambda x: -sum(x[1].values())):
        print(f"{sum(by_crate.values()):5}", *(f"{by_crate[x]:8}" for x in crates), "", cause)
    if "--rest" in sys.argv:
        print(*rest, sep="\n")


if __name__ == "__main__":
    main()

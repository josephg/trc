#!/usr/bin/env python3
"""Writes core/src/codes.txt: which code (E0308) belongs to which first line of an error of rustc.

    tools/codes.py                 writes the file from what rustc's tests (tools/rusttests.py) say in their .stderr
    tools/codes.py --ambiguous     shows the lines that have more than one code: there our compiler must say it itself

In the lines `*` stands for what is between backquotes, and `0` for a number: see core/src/codes.rs, which reads it.
"""
import argparse
import collections
import glob
import os
import re
import sys

import upstream

FILE = os.path.join(upstream.ROOT, "core/src/codes.txt")
ERROR = re.compile(r"^error(?:\[(E\d+)\])?: ([^\n]+)", re.M)


def pattern(line):
    return re.sub(r"\d+", "0", re.sub(r"`[^`]*`", "`*`", line))


def codes_of_lines(tests):
    """{pattern: Counter of its codes, None for an error without one}"""
    codes = collections.defaultdict(collections.Counter)
    for path in glob.glob(tests + "/tests/ui/**/*.stderr", recursive=True):
        with open(path, errors="replace") as f:
            for code, line in ERROR.findall(f.read()):
                codes[pattern(line)][code or None] += 1
    return codes


def usual(codes):
    """[(pattern, code)] for the patterns that mostly have one."""
    most = ((line, count.most_common(1)[0][0]) for line, count in codes.items())
    return sorted((code, line) for line, code in most if code)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--ambiguous", action="store_true")
    args = parser.parse_args()

    codes = codes_of_lines(upstream.tests_of_rustc())
    if args.ambiguous:
        several = [(sum(count.values()), line, count) for line, count in codes.items() if len(count) > 1]
        for _, line, count in sorted(several, key=lambda x: -x[0]):
            print(line, dict(count))
        return
    lines = usual(codes)
    if not lines:
        sys.exit("no tests of rustc")
    with open(FILE, "w") as f:
        f.writelines(f"{code} {line}\n" for code, line in lines)
    print(f"{len(lines)} lines with a code in {FILE}")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""knowncfgs.py [VERSION] : what rustc itself expects in a `cfg`, for the lint `unexpected_cfgs`.

VERSION is a tag or commit (default: the one that derust follows). Reads what rustc says in its own tests of the lint and
writes core/src/lib/cfgs.txt: a line for each name, with its values; `-`: also without a value; `""`: the empty one."""
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGET = ROOT / "core/src/lib/cfgs.txt"
TESTS = ["well-known-values", "target_feature"]


def read(text):
    """{name: its values} of one file; the list of values may go over many lines."""
    found = {name: ["-"] for name in re.findall(r"no expected value for `(\w+)`", text)}
    for name, values in re.findall(r"expected values for `(\w+)` are: (.*?)\n   = ", text, re.S):
        plain = re.findall(r"`([^`]*)`", values)
        found[name] = (["-"] if "(none)" in values else []) + [value or '""' for value in plain]
    return found


def tests_folder(version):
    command = [sys.executable, ROOT / "tools/rusttests.py", *version]
    return pathlib.Path(subprocess.run(command, stdout=subprocess.PIPE, text=True, check=True).stdout.strip())


def main():
    known = {}
    folder = tests_folder(sys.argv[1:]) / "tests/ui/check-cfg"
    for test in TESTS:
        known.update(read((folder / f"{test}.stderr").read_text()))
    TARGET.write_text("".join(f"{name} {' '.join(known[name])}\n" for name in sorted(known)))
    print(f"cfgs       {len(known)} names, {sum(map(len, known.values()))} values")


if __name__ == "__main__":
    main()

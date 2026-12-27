#!/usr/bin/env python3
"""tests/loans.py COMPILER: loans that go a long way before they count, one fn per line of tests/loans/*.txt.

A line is `VERDICT: body`, or `VERDICT / VERDICT: body` where `-C borrowck=nll` has another one than the default: `valid`, or what rustc says of it.
Only whether the fn is rejected counts, not the code. What the fns call is the prelude of tools/loanfuzz.py, which also finds new ones.
`tests/loans.py --write FILE < BODIES` asks rustc: the nightly one with -Zpolonius=next, and that of PATH.
"""
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import borrowcheck  # noqa: E402
import loanfuzz  # noqa: E402

NLL = ["-C", "borrowck=nll"]


def parsed(line):
    """The verdicts, by default and of NLL, and the body."""
    verdicts, body = line.split(": ", 1)
    both = verdicts.split(" / ")
    return both[0], both[-1], body


def failures(compiler, path, fns):
    """The lines about which the compiler says something else."""
    loanfuzz.write(path, [body for _, _, body in fns])
    for name, options, column in (("default", [], 0), ("nll", NLL, 1)):
        found = loanfuzz.derust(compiler, path, options)
        for i, fn in enumerate(fns):
            if bool(found.get(i)) != (fn[column] != "valid"):
                yield f"{name}: rustc says {fn[column]}, derust {', '.join(sorted(found.get(i, ['valid'])))}: {fn[2]}"


def written(path, bodies):
    """The lines for these bodies, as rustc judges them."""
    loanfuzz.write(path, bodies)
    judges = [loanfuzz.rustc(path, options) for options in (["+nightly", "-Zpolonius=next"], [])]
    for i, body in enumerate(bodies):
        a, b = (", ".join(sorted(found.get(i, ["valid"]))) for found in judges)
        yield f"{a}: {body}" if a == b else f"{a} / {b}: {body}"


def main():
    with tempfile.TemporaryDirectory() as folder:
        path = f"{folder}/loans.rs"
        if sys.argv[1] == "--write":
            bodies = list(dict.fromkeys(line.strip() for line in sys.stdin if line.strip()))
            Path(sys.argv[2]).write_text("\n".join(written(path, bodies)) + "\n")
            return 0
        borrowcheck.or_not_run()
        failed = False
        for source in sorted(Path(__file__).with_name("loans").glob("*.txt")):
            fns = [parsed(line) for line in source.read_text().splitlines()]
            problems = list(failures(str(Path(sys.argv[1]).resolve()), path, fns))
            print("\n".join([f"FAIL {source.name}: {p}" for p in problems] or [f"ok {source.name}: {len(fns)} fns"]))
            failed |= bool(problems)
        return failed


if __name__ == "__main__":
    raise SystemExit(main())

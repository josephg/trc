#!/usr/bin/env python3
"""tests/saidwarn.py DERUST: are the warnings for tests/said_warnings/NAME.rs those in NAME.txt, and is nothing else said?

A first line `// options: ..` of a source gives more options. --update writes what is said now; compare that with what rustc says."""
import os
import pathlib
import shlex
import subprocess
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "tools"))
import borrowcheck  # noqa: E402

# With it the compiler checks itself, too.
os.environ.setdefault("DERUST_STRICT", "1")
HERE = pathlib.Path(__file__).resolve().parent / "said_warnings"


def options(name):
    first = (HERE / f"{name}.rs").read_text().split("\n", 1)[0]
    return shlex.split(first.removeprefix("// options:")) if first.startswith("// options:") else []


def said(compiler, name):
    with tempfile.TemporaryDirectory() as folder:
        command = [compiler, "--edition", "2021", "--crate-type", "lib", "--warnings", *options(name), f"{name}.rs", "-o", f"{folder}/lib"]
        done = subprocess.run(command, cwd=HERE, capture_output=True, text=True, timeout=60)
    text = "".join(x for x in done.stderr.splitlines(True) if not x.startswith("derust: "))
    return text + f"exit {done.returncode}\n"


def main():
    update = "--update" in sys.argv
    compiler = str(pathlib.Path(next(x for x in sys.argv[1:] if x != "--update")).resolve())
    wrong = 0
    for source in sorted(HERE.glob("*.rs")):
        text, known = said(compiler, source.stem), source.with_suffix(".txt")
        if not borrowcheck.ON and "unused_mut" in known.read_text():
            # Only the borrow checker knows that. Without it nothing is said, rather than something wrong.
            if "does not need to be mutable" in text:
                wrong += 1
                print(f"{source.name}: a guess, as the borrow checker is off\n{text}")
            continue
        if update:
            known.write_text(text)
        elif text != known.read_text():
            wrong += 1
            print(f"{source.name}: said is\n{text}")
    print(f"warnings: {wrong} files with others" if wrong else "warnings: ok")
    return 1 if wrong else 0


if __name__ == "__main__":
    raise SystemExit(main())

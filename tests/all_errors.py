#!/usr/bin/env python3
"""tests/all_errors.py COMPILER [FILE ..]: of the wrong programs in tests/all_errors every error is told, as by rustc.

Code, first line and place of each are compared, and that is the same text with one thread and with eight, and when
nothing is made but metadata, as in `cargo check`. Of those in
tests/all_errors/whole the whole text is that of rustc, and with --error-format=json each field.
In first_errors.txt each line is a program that is not finished: the whole text of its first error is that of rustc.
"""
import difflib
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
# With it rustc says more, as to those who work on the library.
os.environ.pop("RUSTC_BOOTSTRAP", None)
# A panic is in a macro of the library, whose text we do not have; two places of the error stand in another order; rustc
# has a label without text, or a help, which only JSON shows; changes within a text are told as of the whole text.
OTHER_JSON = {
    "constants.rs",
    "brackets_mixed.rs",
    "left_out.rs",
    "placeholders.rs",
    "format_texts.rs",
    "operands.rs",
    "casts_of_pointers.rs",
    "asserted.rs",
    "helps_in_the_line.rs",
    "methods_and_bounds.rs",
}
sys.path.insert(0, str(HERE.parent / "tools"))
import json_messages  # noqa: E402
import messages  # noqa: E402
import rustversion  # noqa: E402


# DERUST_BORROWCK=no tests all else: what tests/needs_borrowck.txt names has errors that only the borrow checker tells.
WITHOUT = set((HERE / "needs_borrowck.txt").read_text().splitlines()) if os.environ.get("DERUST_BORROWCK") == "no" else set()


def said(command, source, directory):
    """What a compiler says about `source`, which it must reject."""
    command = [*command, "--edition", "2021", str(source), "-o", f"{directory}/out"]
    done = subprocess.run(command, capture_output=True, text=True, timeout=60)
    if done.returncode != 1:
        return f"exit {done.returncode} instead of 1"
    # rustc looks for the source of its library among what rustup has installed; ours is in the compiler.
    return re.sub(r"(--> |::: )\S*/library/", r"\1/library/", done.stderr)


def failure(compiler, source, directory):
    """What is wrong with the errors for `source`, or None."""
    one, many = (said([compiler, "-j", threads], source, directory) for threads in ("1", "8"))
    if one != many:
        return f"with -j 1:\n{one}\nwith -j 8:\n{many}"
    check = said([compiler, "--emit=metadata"], source, directory)
    if check != one:
        return f"a check says something else than a build:\n{difference(one, check)}"
    of_rustc = said(["rustc", f"+{rustversion.VERSION}"], source, directory)
    if source.parent.name == "whole":
        return difference(one, of_rustc) or difference_in_json(compiler, source)
    ours = messages.errors_in(one)
    theirs = messages.errors_in(of_rustc)
    lines = [f"only from us: {e}" for e in ours if e not in theirs]
    lines += [f"only from rustc: {e}" for e in theirs if e not in ours]
    if not theirs:
        lines.append("rustc tells no error")
    return "\n".join(lines) or None


def difference_in_json(compiler, source):
    if source.name in OTHER_JSON:
        return None
    score = json_messages.Score()
    json_messages.compare_file(compiler, str(source), ["--edition", "2021"], score)
    return "\n".join(["with --error-format=json:", *score.different]) if score.different else None


def difference(ours, theirs):
    """The lines that only one of the compilers prints."""
    lines = difflib.unified_diff(theirs.splitlines(), ours.splitlines(), "rustc", "derust", lineterm="", n=5)
    return "\n".join(lines) or None


def first_error(text):
    return text.split("\n\n")[0]


def failure_of_line(compiler, line, directory):
    """Like `failure`, for a line of first_errors.txt, in which `\\n` is a new line."""
    source = Path(directory) / "line.rs"
    source.write_text(line.replace("\\n", "\n") + "\nfn main() {}\n")
    ours = said([compiler], source, directory)
    theirs = said(["rustc", f"+{rustversion.VERSION}"], source, directory)
    return difference(first_error(ours), first_error(theirs))


def main():
    compiler, *files = sys.argv[1:]
    sources = [Path(f) for f in files] or sorted((HERE / "all_errors").rglob("*.rs"))
    subprocess.run([compiler, "--make-std"], capture_output=True, timeout=600)
    failed = 0
    with tempfile.TemporaryDirectory() as directory:
        for source in sources:
            if f"tests/{source.relative_to(HERE)}" in WITHOUT if source.is_relative_to(HERE) else False:
                continue
            why = failure(compiler, source, directory)
            print(f"FAIL {source.name}:\n{why}" if why else f"ok {source.name}")
            failed += bool(why)
        lines = [] if files else (HERE / "all_errors" / "first_errors.txt").read_text().splitlines()
        for line in lines:
            if f"first_errors.txt: {line}" in WITHOUT:
                continue
            why = failure_of_line(compiler, line, directory)
            print(f"FAIL {line}:\n{why}" if why else f"ok {line}")
            failed += bool(why)
    sys.exit(failed != 0)


main()

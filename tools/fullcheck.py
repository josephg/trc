#!/usr/bin/env python3
"""fullcheck.py COMPILER FILES.. [-j JOBS] : do the quick paths of the borrow checker change any answer?

The checker clears most bodies by a short look (calls that lend for their own time only, `straight`, `calm`, `risky`). Each program is compiled as usual
and with -C borrowck=full, which takes none of them, and the errors are compared.
  MISSED     only the full check finds an error: a quick path has cleared what it must not
  HIDDEN     only the full check is undecided: there is something that it cannot answer, and nobody sees it
  other      the errors differ in another way
--crates: also the real crates of tools/realcrates.py, which must compile either way."""
import collections, os, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

import borrowcheck

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def errors(command):
    try:
        done = subprocess.run(["bash", "-c", 'ulimit -t 40; exec "$@"', "x", *command], capture_output=True, text=True, errors="replace",
                              stdin=subprocess.DEVNULL, timeout=120)
    except subprocess.TimeoutExpired:
        return ("error: out of time",)
    skip = ("aborting due", "could not compile")
    return tuple(line for line in done.stderr.split("\n") if line.startswith("error") and not any(s in line for s in skip))


def flags(path):
    """The options that the program asks for, in our tests or in those of rustc."""
    text = open(path, errors="replace").read()
    own = re.match(r"// flags: (.*)", text)
    if own:
        return own[1].split()
    edition = re.search(r"//@.*edition: *(\d+)", text) or re.match(r"// edition: (\d+)", text)
    default = "2015" if "/tests/ui/" in path else "2021"
    return ["--edition=" + (edition[1] if edition else default), *" ".join(re.findall(r"//@ *compile-flags: *(.*)", text)).split()]


def main():
    borrowcheck.or_not_run()
    args = sys.argv[1:]
    jobs = int(args.pop(args.index("-j") + 1)) if "-j" in args else 4
    args = [a for a in args if a != "-j"]
    crates = "--crates" in args
    compiler, *files = [a for a in args if a != "--crates"]
    compiler = os.path.abspath(compiler)
    counts = collections.Counter()
    with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor(jobs) as pool:
        def look(i):
            command = [compiler, *flags(files[i]), files[i], "-o", f"{tmp}/{i}"]
            return errors(command), errors([*command, "-C", "borrowck=full"])

        for path, (short, full) in zip(files, pool.map(look, range(len(files)))):
            if short == full:
                counts["same"] += 1
                continue
            undecided = any("internal compiler error" in line for line in full)
            kind = "HIDDEN" if undecided else "MISSED" if len(full) > len(short) else "other"
            counts[kind] += 1
            new = [line for line in full if line not in short] or full or ("-",)
            print(f"{kind} {path}: {new[0][:200]}")
        if crates:
            wrapper = f"{tmp}/full"
            open(wrapper, "w").write(f'#!/bin/sh\nexec "{compiler}" -C borrowck=full "$@"\n')
            os.chmod(wrapper, 0o755)
            subprocess.run([sys.executable, f"{ROOT}/tools/realcrates.py", wrapper, "-j", str(jobs)])
    print(dict(counts))
    sys.exit(counts["MISSED"] + counts["HIDDEN"] != 0)


main()

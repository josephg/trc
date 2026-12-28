#!/usr/bin/env python3
"""The door of the new core (core/src/door.rs) over real tables: the programs of tests/run* are valid, so `core/body` has to read each body of theirs
without an error, or name what it lacks. And each type has to come back from the solver's form as it was.

    tests/door.py DERUST [--update] [FILE.. | -]

What is called wrong all the same stands in tests/door.txt, a line for each body, and has to go. So do the counts there: how many bodies were read, at
least, and how many lack what, at most. --update writes the file anew.
Of other files, or those that stdin names, it prints what it finds: with programs that have errors only a crash is a fault."""
import collections, concurrent.futures, glob, os, re, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
LIST = f"{HERE}/door.txt"


def survey(compiler, path, folder):
    edition = re.search(r"^// *edition: *(\d+)", open(path, errors="replace").read(), re.M)
    command = [compiler, "-Z", "core=check", "--edition", edition[1] if edition else "2021", "-Awarnings", "--emit=metadata", path, "-o", f"{folder}/{abs(hash(path))}"]
    name = os.path.relpath(path, HERE)
    try:
        done = subprocess.run(command, capture_output=True, text=True, errors="replace", env={**os.environ, "RUSTC_BOOTSTRAP": "1"}, timeout=30)
    except subprocess.TimeoutExpired:
        return [f"{name}: crash, no end in 30 s"], collections.Counter()
    rows = [row[5:] for row in done.stderr.splitlines() if row.startswith("core ")]
    faults = [f"{name}: {row}" for row in rows if row.startswith(("wrong", "crash", "type:"))]
    if done.returncode not in (0, 1) or "panicked at" in done.stderr:
        faults.append(f"{name}: crash {(re.search(r'panicked at ([^:]+)', done.stderr) or ['', '?'])[1]}")
    counts = collections.Counter()
    for row in rows:
        if found := re.match(r"(bodies|types): (\d+)", row):
            counts[found[1]] += int(found[2])
        elif found := re.match(r"lacks: (\d+) (\w+)", row):
            counts[f"lacks {found[2]}"] += int(found[1])
    return faults, counts


def main():
    compiler, *rest = sys.argv[1:]
    update, files = "--update" in rest, [x for x in rest if x != "--update"]
    if files == ["-"]:
        files = sys.stdin.read().split()
    programs = files or sorted(glob.glob(f"{HERE}/run*/*.rs"))
    faults, counts = [], collections.Counter()
    with tempfile.TemporaryDirectory() as folder, concurrent.futures.ThreadPoolExecutor(int(os.environ.get("CORES", "4"))) as pool:
        for more, some in pool.map(lambda path: survey(os.path.abspath(compiler), path, folder), programs):
            faults += more
            counts += some
    said = [f"{what} = {n}" for what, n in sorted(counts.items())] + sorted(faults)
    if files:
        return print(*said, sep="\n")
    if update:
        open(LIST, "w").write("\n".join(said) + "\n")
    known = open(LIST).read().splitlines()
    before = {what: int(n) for what, n in (row.split(" = ") for row in known if " = " in row)}
    bad = [f"new: {row}" for row in said if " = " not in row and row not in known]
    bad += [f"gone, take it out of the list: {row}" for row in known if " = " not in row and row not in said]
    bad += [f"fewer {what}: {counts[what]}, not {before[what]}" for what in ("bodies", "types") if counts[what] < before.get(what, 1)]
    bad += [f"more {what}: {n}, not {before.get(what, 0)}" for what, n in counts.items() if what.startswith("lacks") and n > before.get(what, 0)]
    print(*(bad or said[:60]), sep="\n")
    print(f"door: {counts['bodies']} bodies of {len(programs)} programs read, {len(faults)} faults, {len(bad)} not as listed")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())

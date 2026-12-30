#!/usr/bin/env python3
"""tests/borrowck.py COMPILER [--update] : what the borrow checker says of code whose verdict we know.

    wrong    programs that only a borrow checker rejects, those of tests/needs_borrowck.txt and tests/lifetimes/bad: it has to reject them
    valid    our programs that run, tests/lifetimes/good, and the crates of tests/realcrates.txt, alone: it must not reject any
    ui       rustc's tests/ui by code and line, counted by core/borrows/ui.py. Only with --ui, as it takes minutes

tests/borrowck.txt is the list of what is still wrong: `accepted FILE`, `refused FILE`, `refused crate NAME`. Anything else that is wrong fails, and what is
gone from it is told. --update writes it anew. The tests that compile and run code have loans and lifetimes off, see tools/borrowcheck.py."""
import concurrent.futures
import glob
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
os.chdir(ROOT)
sys.path.insert(0, str(ROOT / "tools"))
import scores  # noqa: E402

LIST = ROOT / "tests" / "borrowck.txt"
SECONDS = 60
JOBS = int(os.environ.get("CORES", 8))


def compiled(compiler, path, folder, how):
    """None if it is accepted, else the first error."""
    main = f"{path}/main.rs" if os.path.isdir(path) else path
    text = Path(main).read_text(errors="replace")
    edition = re.search(r"^// *edition: *(\d+)", text, re.M)
    flags = re.match(r"// flags: (.*)", text)
    kind = [] if re.search(r"\bfn main\b", text) else ["--crate-type", "lib"]
    command = [compiler, "-C", f"borrowck={how}", "--edition", edition[1] if edition else "2021", *kind, *(flags[1].split() if flags else []), "-Awarnings"]
    try:
        done = subprocess.run([*command, main, "-o", f"{folder}/{abs(hash((path, how)))}"], capture_output=True, text=True, errors="replace", timeout=SECONDS,
                              env={**os.environ, "RUSTC_BOOTSTRAP": "1"})
    except subprocess.TimeoutExpired:
        return f"more than {SECONDS} s"
    if done.returncode == 0:
        return None
    error = re.search(r"^error[^\n]*", done.stderr, re.M)
    return error[0] if error else f"exit {done.returncode}"


def of_wrong(compiler, folder, pool):
    """Of the programs that are to be rejected, those that are not."""
    names = [x for x in (ROOT / "tests/needs_borrowck.txt").read_text().split("\n") if x and os.path.exists(x)] + sorted(glob.glob("tests/lifetimes/bad/*.rs"))
    said = pool.map(lambda path: compiled(compiler, path, folder, "yes"), names)
    # A crash is no verdict.
    is_missed = lambda error: error is None or "internal compiler error" in error or error.startswith("more than")
    return names, {f"accepted {name}": error or "" for name, error in zip(names, said) if is_missed(error)}


def of_valid(compiler, folder, pool):
    """Of our programs, those that are rejected with the borrow checker only."""
    names = sorted([x for x in glob.glob("tests/run_*/*.rs")] + glob.glob("tests/lifetimes/good/*.rs"))
    said = pool.map(lambda path: compiled(compiler, path, folder, "yes"), names)
    refused = {name: error for name, error in zip(names, said) if error}
    without = pool.map(lambda path: compiled(compiler, path, folder, "no"), refused)
    return names, {f"refused {name}": error for (name, error), other in zip(refused.items(), without) if other is None}


def of_crates(compiler):
    """The same of real crates: how many there are, and which are rejected."""
    found = []
    for how in ("yes", "no"):
        done = subprocess.run([sys.executable, "tools/realcrates.py", compiler, "-j", str(JOBS)], capture_output=True, text=True, errors="replace",
                              env={**{k: v for k, v in os.environ.items() if k != "Q_SCORES"}, "DERUST_BORROWCK": how})
        counts = re.search(r"^real crates: \d+ of (\d+) compile", done.stdout, re.M)
        if not counts:
            raise SystemExit(f"tools/realcrates.py: {(done.stdout + done.stderr)[-800:]}")
        found.append({m[1]: m[2].strip() for m in re.finditer(r"^WORSE: (\S+)(.*)", done.stdout, re.M)})
    return int(counts[1]), {f"refused crate {name}": error for name, error in found[0].items() if name not in found[1]}


def main():
    compiler = os.path.abspath(sys.argv[1])
    with tempfile.TemporaryDirectory() as folder, concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
        wrong, missed = of_wrong(compiler, folder, pool)
        valid, refused = of_valid(compiler, folder, pool)
    crates, refused_crates = of_crates(compiler)
    print(f"borrowck: rejects {len(wrong) - len(missed)} of {len(wrong)} wrong programs; refuses {len(refused)} of {len(valid)} valid ones, "
          f"and {len(refused_crates)} of {crates} real crates")
    if "Q_SCORES" in os.environ:
        scores.tell(compiler, "borrowck-wrong", len(wrong) - len(missed), len(wrong))
        scores.tell(compiler, "borrowck-valid", len(valid) + crates - len(refused) - len(refused_crates), len(valid) + crates)
    now = {**missed, **refused, **refused_crates}
    if "--update" in sys.argv:
        LIST.write_text("".join(f"{x}\n" for x in sorted(now)))
        return 0
    known = set(LIST.read_text().splitlines())
    new = sorted(set(now) - known)
    print(*(f"NEW: {x}: {now[x]}" for x in new), *(f"gone, take it out of tests/borrowck.txt: {x}" for x in sorted(known - set(now))), sep="\n")
    status = bool(new)
    if "--ui" in sys.argv:
        status |= subprocess.run([sys.executable, "core/borrows/ui.py", compiler]).returncode != 0
    return status


if __name__ == "__main__":
    raise SystemExit(main())

#!/usr/bin/env python3
"""Builds the reader of bodies from this work tree and judges it: q test --data bodies -- core/body/lab/judge.py

    judge.py                the 11 crates against rustc's facts, whether `derust-borrows` finds nothing wrong in them and in std, and whether the instructions are those of accepted.txt, also without
                            notes and with all that is told to a borrow checker
    judge.py --quick        the same for three small crates
    judge.py --count        also the instructions of the processor for each body, beside those of the build NAME (--beside NAME)
    judge.py --asserts      with the checks of the reader's own state turned on
    judge.py --accept       also leaves the instructions in kept/accepted, for q test --keep bodies-accepted=kept/accepted, and prints their hashes
                            for accepted.txt
    judge.py --keep NAME    leaves the build in kept/NAME; with q test --keep reader-NAME=kept/NAME it is on the Mac, for --beside and two_builds.sh

The lab is designs/joined-tuned. What it said and wrote is in `lab` of the data `bodies` (q data), what rustc says of the crates in `crates` and `std`,
from `dump.sh`.
"""
import argparse
import collections
import concurrent.futures
import hashlib
import os
import re
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
CORE = os.path.dirname(os.path.dirname(HERE))
ALL = os.environ.get("DATA", "/no-data")  # by the queue
DATA = f"{ALL}/bodies/crates/out"
LAB = f"{ALL}/bodies/lab"
LAB_BUILD = "s13"
OUT = os.path.abspath("kept")
CRATES = """bstr@1.12.1 hashbrown@0.17.2 serde_json@1.0.157 itertools@0.15.0 time@0.3.55 rayon@1.12.0 clap_builder@4.6.7 serde_core@1.0.230
regex_automata@0.4.19 syn@3.0.12 tokio@1.54.1""".split()
QUICK = ["bstr@1.12.1", "hashbrown@0.17.2", "serde_json@1.0.157"]
OWN, OWN_BODIES = "all@0.0.0", 19
# The lab has 21,671 right.
BODIES, RIGHT = 22_463, 22_062
# The comparison leaves some facts out on purpose, so a change of one of them is not found. 504 of them with the reader of f9563ce37 on the
# same data (#2216); the 33 bodies of `time` that are right since then bring two more, and
# the 77 with constants as arguments four; the 102 that index an array by a range three.
SPOILT = 513
# rustc takes all bodies of these crates and of core, alloc and std. So many the reader calls wrong, which it must never do: what it can't read is
# `missing`. This number may only fall.
TAKEN = {DATA: CRATES, f"{ALL}/bodies/std/out": ["core@0.0.0", "alloc@0.0.0", "std@0.0.0"]}
CALLED_WRONG = 0
# Of the same crates: bodies with something that rustc's facts can't say here, as `asm!`, or that a scope of this lab can't: 8 of them have one
# name for two things, each in a block of its own.
LEFT_OUT = 2_587
# Bodies of these crates in which `derust-borrows` looks for faults.
LOOKED_AT = 53_200


# Told otherwise than rustc does, where the lab said nothing as it refused the body. Each with its cause.
KNOWN = {
    # Raw pointers that are compared: rustc does not lend them first.
    "tokio@1.54.1": {"tokio::io::util::take::{impl#2}::poll_read"},
    # rustc writes a coercion from `Arc<dyn Any + Send + Sync>` to the same type.
    "clap_builder@4.6.7": {"clap_builder::util::any_value::{impl#1}::downcast_into"},
}


def sources():
    """All files that the build reads, and a hash of them."""
    found = [f"{CORE}/Cargo.toml", f"{CORE}/Cargo.lock"]
    for part in ("body", "traits"):
        for folder, inner, names in os.walk(f"{CORE}/{part}"):
            inner[:] = [x for x in inner if x != "target"]
            found += [f"{folder}/{x}" for x in names if x.endswith((".rs", ".toml"))]
    digest = hashlib.sha256()
    for path in sorted(found):
        digest.update(os.path.relpath(path, CORE).encode() + b"\0" + open(path, "rb").read())
    return len(found), digest.hexdigest()[:16]


def build(asserts):
    """In this work tree, as others may build theirs at the same time."""
    target = f"{CORE}/target/body{'-asserts' if asserts else ''}"
    command = ["cargo", "build", "--release", "-q", "-p", "derust-body-lab", "--target-dir", target]
    environment = dict(os.environ, RUSTFLAGS="-Ctarget-cpu=znver3 -Awarnings" + (" -Cdebug-assertions" if asserts else ""))
    subprocess.run(command, cwd=CORE, env=environment, check=True)
    return f"{target}/release/derust-body-lab"


def run(binary, *args):
    done = subprocess.run([binary, DATA, *args], capture_output=True, text=True, errors="replace")
    if done.returncode:
        sys.exit(f"judge.py: {' '.join(args)} ends with {done.returncode}\n{done.stdout[-2000:]}{done.stderr[-2000:]}")
    return done.stdout


def read(path):
    with open(path, errors="replace") as f:
        return f.read()


def bodies_of(said):
    """What was said of bodies that are not right, as pairs of the body's name and the text."""
    text = re.split(r"^\S+: \d+ of ", said, maxsplit=1, flags=re.M)[0]
    # Not compared: places in the reader's own code, and the names that errors have here.
    text = re.sub(r"^    panic .*", "    panic", text, flags=re.M)
    # The lab wrote brackets with nothing in them.
    text = text.replace("<> ==", " ==")
    text = re.sub(r"^(    error E\d+) \w+ at", r"\1 at", text, flags=re.M)
    return [tuple(x.split("\n", 1)) for x in re.split(r"\n(?!    )", text) if "\n" in x]


def accepted():
    """By crate: the hash of all instructions that were accepted last, and how many bodies have any."""
    lines = [line.split(" ") for line in read(f"{HERE}/accepted.txt").splitlines() if not line.startswith("#")]
    return {crate: digest for crate, digest in lines}


def is_refused(text):
    return text.startswith(("    error", "    missing", "    panic"))


def judge(binary, crate, accept):
    """Bodies, those that are right, spoilt facts that were not found, bodies whose instructions were compared, and what differs from the lab."""
    said = run(binary, crate, "check", "--show", "1000000")
    right, total = map(int, re.search(r"^\S+: (\d+) of (\d+) right", said, re.M).groups())
    spoilt = run(binary, crate, "spoil")
    missed, _ = map(int, re.search(r"^\S+: (\d+) of (\d+) right", spoilt, re.M).groups())
    said_of = dict(bodies_of(said))
    expected = KNOWN.get(crate, set())
    differ = [f"{name} is right, or not there: take it out of KNOWN" for name in expected if name not in said_of]
    theirs = bodies_of(read(f"{LAB}/said/{LAB_BUILD}/{crate}--tree"))
    known, refused = {}, {name for name, text in theirs if is_refused(text)}
    for name, text in theirs:
        known.setdefault(name, set()).update(text.splitlines())
    # The lab had no name for what it could not read, and called it an error.
    for name, text in bodies_of(said):
        before = known.get(name, set())
        # Fewer things wrong than the lab has is no difference to report.
        if name not in expected and not set(text.splitlines()) <= before and not (text.startswith("    missing") and name in refused):
            lab = next((x for n, x in theirs if n == name), "right")
            differ.append(f"said of {name}:\n{text}\n  the lab:\n{lab}")
    # It fails if a body is not the same without notes, or by telling what a borrow checker wants, or if that is not whole.
    run(binary, crate, "notes")
    code = run(binary, crate, "code").splitlines()
    flags, nodes = map(int, re.findall(r"\d+", code.pop()))
    text = "\n".join(code) + "\n"
    digest, wanted = hashlib.sha256(text.encode()).hexdigest()[:16], accepted().get(crate)
    if digest != wanted:
        # Which they are is told only with the accepted ones: q test --data bodies,bodies-accepted
        path = f"{ALL}/bodies-accepted/{wanted}"
        old = read(path).splitlines() if os.path.exists(path) else []
        changed = [f"code: {ours}\n    was {was}" for ours, was in zip(code, old) if ours != was]
        differ += changed or [f"code: all of {crate} together is {digest}, accepted was {wanted}"]
    if accept:
        os.makedirs(f"{OUT}/accepted", exist_ok=True)
        with open(f"{OUT}/accepted/{digest}", "w") as f:
            f.write(text)
    return crate, total, right, missed, len(code), differ, digest, flags, nodes


def own_crate(binary):
    """`crates/src` and `crates/refused.rs`: bodies that are all right, and functions that rustc refuses."""
    said = run(binary, OWN, "check", "--show", "1000000")
    right, total = map(int, re.search(r"^\S+: (\d+) of (\d+) right", said, re.M).groups())
    print(f"{right} of {total} bodies of our own crate right, wanted are {OWN_BODIES}")
    print(run(binary, OWN, "verdicts", f"{HERE}/crates/refused.rs").strip())
    if right != total or total != OWN_BODIES:
        print(said)
    return right == total == OWN_BODIES


def called_wrong(binary, folder, crate):
    """The errors that the reader finds, by code: the first of each body; and how many bodies are left out."""
    done = subprocess.run([binary, folder, crate, "check", "--show", "1000000"], capture_output=True, text=True, errors="replace")
    if done.returncode or " right (" not in done.stdout:
        sys.exit(f"judge.py: {crate} ends with {done.returncode}\n{done.stderr[-2000:]}")
    left_out = int(re.search(r" wrong, (\d+) left out$", done.stdout, re.M)[1])
    return re.findall(r"^\S.*\n    error (E\d+ \w+) at", done.stdout, re.M), left_out


def borrows(binary, folder, crate):
    """How many bodies were looked at for their moves and borrows, and the faults."""
    said = subprocess.run([binary, folder, crate, "borrows"], capture_output=True, text=True, errors="replace").stdout
    done = re.search(r"^(\d+) bodies checked, (\d+) faults", said, re.M) or sys.exit(f"judge.py: {crate} borrows says {said[-2000:]}")
    return int(done[1]), [line for line in said.splitlines() if line.startswith("FAULT")]


def count(binary, crate, *switches):
    """Instructions of the processor for one body: when all is new, and then with the answers to questions known."""
    command = ["perf", "stat", "-x,", "-e", "instructions:u", binary, DATA, crate, "count"]
    totals = []
    # `--tree`: the first build kept, `imported`, has the reader without a tree as well.
    for rounds in ("0", "1", "4"):
        done = subprocess.run([*command, rounds, "--tree", *switches], capture_output=True, text=True)
        totals.append(int(done.stderr.strip().splitlines()[-1].split(",")[0]))
    bodies = len(read(f"{LAB}/code/{LAB_BUILD}/{crate}").splitlines())
    return (totals[1] - totals[0]) / bodies, (totals[2] - totals[1]) / 3 / bodies


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--quick", action="store_true")
    parser.add_argument("--count", action="store_true")
    parser.add_argument("--asserts", action="store_true")
    parser.add_argument("--beside", default="imported")
    parser.add_argument("--accept", action="store_true")
    parser.add_argument("--keep")
    parser.add_argument("-j", type=int, default=int(os.environ.get("CORES", 2)), help="how many crates at once")
    args = parser.parse_args()
    crates = QUICK if args.quick else CRATES
    lacking = [x for x in (DATA, *TAKEN, f"{LAB}/said/{LAB_BUILD}", f"{LAB}/code/{LAB_BUILD}") if not os.path.isdir(x)]
    if lacking:
        print(f"NOT RUN: {', '.join(lacking)}: it needs q test --data bodies")
        return 0
    files, digest = sources()
    print(f"built from {CORE}: {files} files, hash {digest}")
    binary = build(args.asserts)
    if args.keep:
        os.makedirs(OUT, exist_ok=True)
        shutil.copy2(binary, f"{OUT}/{args.keep}")
    with concurrent.futures.ThreadPoolExecutor(args.j) as pool:
        results = list(pool.map(lambda x: judge(binary, x, args.accept), crates))
    bodies, right, missed, written, differ, digests, flags, nodes = 0, 0, 0, 0, [], {}, 0, 0
    taken = [(folder, crate) for folder, crates in TAKEN.items() for crate in crates] if not args.quick else []
    with concurrent.futures.ThreadPoolExecutor(args.j) as pool:
        found = list(pool.map(lambda x: called_wrong(binary, *x), taken))
    # rustc has no error for any of them, so `derust-borrows` must have none.
    with concurrent.futures.ThreadPoolExecutor(args.j) as pool:
        borrowed = list(pool.map(lambda x: borrows(binary, *x), taken or [(DATA, crate) for crate in crates]))
    errors, left_out = [error for some, _ in found for error in some], sum(count for _, count in found)
    for crate, total, good, unseen, code, other, digest, flagged, chained in results:
        digests[crate], flags, nodes = digest, flags + flagged, nodes + chained
        print(f"  {crate:24} {good:6} of {total:6} right, {unseen:4} spoilt facts not found, {code:6} with instructions, {len(other)} differ")
        bodies, right, missed, written, differ = bodies + total, right + good, missed + unseen, written + code, differ + other
    print(f"{right} of {bodies} bodies right; of {bodies} spoilt ones {missed} not found; instructions of {written} compared, {len(differ)} differ")
    for text in differ[:20]:
        print(text[:600])
    print(f"{flags} flags and {nodes} nodes for drops")
    by_code = ", ".join(f"{n} {error}" for error, n in collections.Counter(errors).most_common())
    print(f"{len(errors)} bodies of {len(taken)} crates called wrong that rustc takes: {by_code}; {left_out} left out")
    looked_at, faults = sum(n for n, _ in borrowed), [fault for _, some in borrowed for fault in some]
    print(f"{looked_at} of them looked at for moves and borrows, {len(faults)} faults, where rustc has none", *faults[:20], sep="\n")
    if args.accept:
        print("for accepted.txt:\n" + "\n".join(f"{crate} {digest}" for crate, digest in digests.items()))
    own_is_right = own_crate(binary)
    if args.count:
        for crate in ("serde_json@1.0.157", "regex_automata@0.4.19", "syn@3.0.12", "rayon@1.12.0", "clap_builder@4.6.7"):
            old = count(f"{ALL}/reader-{args.beside}/{args.beside}", crate)
            print(f"  {crate:24} instructions a body, all new and then answers known: {args.beside} {old[0]:8.0f} {old[1]:8.0f}", end="")
            for name, switches in (("now", []), ("without notes", ["--no-notes"]), ("and with borrows checked", ["--no-notes", "--borrows"])):
                new = count(binary, crate, *switches)
                print("; " + name + "".join(f" {x:8.0f} ({100 * (x / y - 1):+.1f} %)" for x, y in zip(new, old)), end="")
            print()
    enough = args.quick or bodies >= BODIES and right >= RIGHT and written >= BODIES and missed <= SPOILT
    if not enough:
        print(f"too few: wanted are {RIGHT} right of {BODIES}, and at most {SPOILT} spoilt ones not found")
    if len(errors) > CALLED_WRONG or left_out > LEFT_OUT:
        print(f"more bodies called wrong than {CALLED_WRONG}, or left out than {LEFT_OUT}")
        enough = False
    if not args.quick and looked_at < LOOKED_AT:
        print(f"fewer than {LOOKED_AT} bodies looked at for moves and borrows")
        enough = False
    return 1 if differ or faults or not enough or not own_is_right else 0


if __name__ == "__main__":
    sys.exit(main())

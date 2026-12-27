#!/usr/bin/env python3
"""What a compiler needs for crates of others, in millions of instructions, with one thread. A part of tools/creeprun.py.

The programs in target/bench are one file each and use no crates; these have macros in the expansions of macros, features and
dependencies. tools/creep.py copies tests/bigtree to target/realcost/bigtree and its crates to target/cargo-home. Cargo compiles
a crate with what it needs, and its call of the compiler is then made again, alone.

    tools/realcost.py COMPILER      for tools/quick.py: fails if a crate needs far more than in the last rows of docs/CREEP.md.
                                    COMPILER may be a plain build, those of the account are PGO builds.
"""
import os
import re
import shlex
import shutil
import subprocess
import sys

CRATES = ["tokio", "serde_core", "syn@3.0.10"]
LOCAL = "syn@3.0.10"  # measured once more as cargo compiles a crate of the workspace, which is what one waits for at work
FORCED = "--force-warn=unused_crate_dependencies"  # cargo asks for that since 1.101
HERE = os.path.abspath("target/realcost")
CARGO_HOME = os.path.abspath("target/cargo-home")
ACCOUNT = "docs/CREEP.md"
MOST = 1.6  # times the least of them; that of quick.py, without LTO, needs 1.3 times what a PGO build does. tools/creep.py finds the small steps
LATE = 5  # rows of the account that have the number
RUNS = 3


def environment(compiler):
    return dict(os.environ, CARGO_HOME=CARGO_HOME, CARGO_NET_OFFLINE="true", RUSTUP_AUTO_INSTALL="0",
                CARGO_TERM_COLOR="never", CARGO_INCREMENTAL="0", RUSTC=compiler)


def calls(compiler, folder):
    """For each crate the words of cargo's call of the compiler and the environment, with all built that they need."""
    shutil.rmtree(f"{HERE}/{folder}", ignore_errors=True)  # cargo shows no call for what is there already
    command = ["cargo", "build", "-vv", "--offline", "--locked", "--manifest-path", f"{HERE}/bigtree/Cargo.toml", "--target-dir", f"{HERE}/{folder}"]
    for crate in CRATES:
        command += ["-p", crate]
    done = subprocess.run(command, env=environment(compiler), capture_output=True, text=True, errors="replace", timeout=300)
    if done.returncode != 0:
        sys.exit(f"the crates do not build with {compiler}:\n{done.stderr[-1500:]}")
    # A variable with the description of a crate may have several lines.
    lines = [shlex.split(x) for x in re.findall(r"^ +Running `(.*?)`$", done.stderr, re.M | re.S)]
    return [call_for(crate, lines, environment(compiler)) for crate in CRATES]


def call_for(crate, lines, variables):
    name, _, version = crate.partition("@")
    for words in lines:
        first = next(i for i, x in enumerate(words) if not re.match(r"\w+=", x))
        own = dict(x.split("=", 1) for x in words[:first])
        if own.get("CARGO_CRATE_NAME") == name and own["CARGO_PKG_VERSION"].startswith(version):
            return words[first:], dict(variables, **own)
    sys.exit(f"cargo has not called the compiler for {crate}")


def as_local(words):
    """The same call for a crate of the workspace: its warnings are told, and cargo forces a lint of its own."""
    kept, skip = [], False
    for word in words:
        if not skip and word != "--cap-lints" and word != FORCED:
            kept.append(word)
        skip = word == "--cap-lints"
    return kept + [FORCED]


def instructions(words, variables):
    """The least of some runs, in millions."""
    counts = []
    for _ in range(RUNS):
        command = ["perf", "stat", "-x,", "-e", "instructions:u", *words, "-j", "1"]
        done = subprocess.run(command, env=variables, cwd=variables["CARGO_MANIFEST_DIR"], capture_output=True, text=True, errors="replace", timeout=120)
        if done.returncode != 0:
            sys.exit(f"the call alone fails:\n{done.stderr[-1500:]}")
        counts.append(int(re.search(r"^(\d+),\w*,instructions", done.stderr, re.M)[1]) / 1e6)
    return min(counts)


def compare(base, new):
    """(crate, instructions with the compiler `base`, with `new`) for each."""
    olds, news = calls(base, "base"), calls(new, "new")
    rows = list(zip(CRATES, olds, news))
    (old, variables), (now, others) = (x[CRATES.index(LOCAL)] for x in (olds, news))
    rows.append((f"{LOCAL} local", (as_local(old), variables), (as_local(now), others)))
    for crate, old, now in rows:
        yield crate, instructions(*old), instructions(*now)


def least_of_late(path):
    """The least of the last rows of the account, by the name of the column: the very last may be of a landing that made it worse."""
    with open(path) as f:
        rows = [[x.strip() for x in line.strip("|\n ").split("|")] for line in f if line.startswith("|")]
    end = next((i for i, row in enumerate(rows) if i > 0 and row[0] == "Date"), len(rows))
    # Not every row has these numbers: a landing without them has a `-`.
    measured = {name: [float(row[i]) for row in rows[2:end] if len(row) > i and row[i] != "-"][-LATE:] for i, name in enumerate(rows[0]) if name.endswith(" M")}
    return {name: min(numbers) for name, numbers in measured.items() if numbers}


def main():
    global CARGO_HOME
    compiler = os.path.abspath(sys.argv[1])
    CARGO_HOME = os.environ.get("CARGO_HOME", CARGO_HOME)
    # Without the self-checks that quick.py asks for. The rows up to 28 December 2026 were taken with the borrow checker.
    os.environ.pop("DERUST_STRICT", None)
    shutil.copytree("tests/bigtree", f"{HERE}/bigtree", dirs_exist_ok=True)
    known = least_of_late(ACCOUNT)
    if not any(f"{crate} M" in known for crate in CRATES):
        print(f"NOT RUN: realcost: the first table of {ACCOUNT} has no numbers of {', '.join(CRATES)} to compare with")
        return 0
    bad = 0
    for crate, call in zip(CRATES, calls(compiler, "alone")):
        if f"{crate} M" not in known:
            print(f"NOT RUN: realcost: {ACCOUNT} has no number of {crate} to compare with")
            continue
        before, now = known[f"{crate} M"], instructions(*call)
        grew = now > MOST * before
        bad += grew
        print(f"{'GREW' if grew else 'ok'}: {crate} takes {now:.0f} M instructions, {before:.0f} after one of the last landings")
    return bad != 0


if __name__ == "__main__":
    sys.exit(main())

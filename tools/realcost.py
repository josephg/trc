#!/usr/bin/env python3
"""tools/realcost.py BASE NEW: what two compilers need for real crates, in millions of instructions, with one thread.

Runs on the machine of tools/host.sh, in ~/src/derust, for tools/creep.sh, which copies tests/bigtree to target/realcost/bigtree and its
crates to target/cargo-home. The programs of creep.sh are one file each and use no crates; these have macros in the expansions of macros,
features and dependencies. Cargo compiles a crate with what it needs, and its call of the compiler is then made again, alone.
A line `GREW ..` for each crate that needs more than 5 % more than with BASE: tools/landing.py shows them."""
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
RUNS = 3
MOST = 1.05


def environment(compiler):
    return dict(os.environ, CARGO_HOME=os.path.abspath("target/cargo-home"), CARGO_NET_OFFLINE="true", RUSTUP_AUTO_INSTALL="0",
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


def main():
    base, new = (os.path.abspath(x) for x in sys.argv[1:3])
    print(f"{'M instr. of real crates':25}{'base':>10}{'new':>10}")
    olds, news = calls(base, "base"), calls(new, "new")
    rows = list(zip(CRATES, olds, news))
    (old, variables), (now, others) = (x[CRATES.index(LOCAL)] for x in (olds, news))
    rows.append((f"{LOCAL}, local", (as_local(old), variables), (as_local(now), others)))
    for crate, old, now in rows:
        before, now = instructions(*old), instructions(*now)
        change = f"{100 * now / before - 100:+.1f}%"
        print(f"  real {crate:18}{before:10.1f}{now:10.1f}{change:>9}")
        if now > MOST * before:
            print(f"GREW {crate}: {change} instructions since the last landing")


if __name__ == "__main__":
    main()

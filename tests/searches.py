#!/usr/bin/env python3
"""tests/searches.py COMPILER [--write] : four searches of ripgrep, built by COMPILER and by rustc: the same answers, and how many instructions.

Fails if an answer is wrong, or if a search needs more than 3 % more than in tests/searches.txt, which also says what rustc's needs. `--write` makes that
file anew. The programs of tests/program_cost.py are small; here vectors, closures and generic fns of several crates work together, and three times a
change that did nothing there made one of these searches a third slower or faster (27 Dec 2026).

Both are built for the processors named here, and never for that of the machine: a .cargo/config.toml in a folder above decides that otherwise.
x86-64 Linux with `perf`. ripgrep and its crates are those of tools/realcost.py."""
import concurrent.futures
import glob
import hashlib
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
KNOWN = f"{HERE}/searches.txt"
SOURCES = os.path.abspath("target/realcost/ripgrep-16.0.0")
CARGO_HOME = os.path.abspath("target/cargo-home")
PROCESSORS = {"x86-64": "-Ctarget-cpu=x86-64", "x86-64-v3": "-Ctarget-cpu=x86-64-v3"}
SEARCHES = {"word": ["-c", "unsafe"], "pattern": ["-c", r"\bfn\s+\w+_\w+\("], "several": ["-ci", "error|warning|panic"], "lines": ["-n", "return"]}
MORE = 1.03
SIZE = 64 << 20
FOLDER = tempfile.TemporaryDirectory(prefix="searches-")


def text(path):
    """The sources of the library, again and again. They are the same everywhere for one version of rustc."""
    root = subprocess.run(["rustc", "--print", "sysroot"], capture_output=True, text=True, check=True).stdout.strip()
    files = sorted(glob.glob(f"{root}/lib/rustlib/src/rust/library/c*/**/*.rs", recursive=True))
    if not files:
        sys.exit("searches.py: no sources of the library (rust-src)")
    once = b"".join(open(f, "rb").read() for f in files)
    whole = (once * (SIZE // len(once) + 1))[:SIZE]
    with open(path, "wb") as f:
        f.write(whole)
    return hashlib.sha256(whole).hexdigest()[:12]


def build(name, compiler, processor):
    """ripgrep by rustc, or by `compiler` for all but what cargo asks of it and build scripts."""
    folder = f"{FOLDER.name}/{name}"
    os.makedirs(folder)
    variables = {**os.environ, "CARGO_HOME": CARGO_HOME, "CARGO_NET_OFFLINE": "true", "CARGO_TARGET_DIR": folder, "CARGO_PROFILE_RELEASE_DEBUG": "0",
                 "RUSTC_BOOTSTRAP": "1", "RUSTFLAGS": PROCESSORS[processor]}
    if compiler:
        variables["RUSTC"] = compiler
    done = subprocess.run(["cargo", "build", "--release", "--bin", "rg", "-j", "4"], cwd=SOURCES, env=variables, capture_output=True, text=True, timeout=600)
    if done.returncode:
        sys.exit(f"{name} does not build:\n{done.stderr[-2000:]}")
    return f"{folder}/release/rg"


def search(program, arguments, path):
    """The answer, and millions of instructions."""
    counted = f"{program}.{hashlib.md5(' '.join(arguments).encode()).hexdigest()}"
    done = subprocess.run(["perf", "stat", "-x,", "-o", counted, "-e", "instructions:u", program, "--no-config", "-j1", *arguments, path], capture_output=True, stdin=subprocess.DEVNULL, timeout=120)
    with open(counted) as f:
        count = re.search(r"^(\d+),\w*,instructions", f.read(), re.M)
    if not count:
        sys.exit("searches.py: perf has not counted")
    return hashlib.sha256(done.stdout).hexdigest(), int(count[1]) / 1e6


def main():
    compiler = os.path.abspath(sys.argv[1])
    counts = shutil.which("perf") and subprocess.run(["perf", "stat", "-e", "instructions:u", "true"], capture_output=True).returncode == 0
    if platform.machine() != "x86_64" or not counts or not os.path.isdir(SOURCES):
        return print("searches.py: only on x86-64 Linux with perf and target/realcost/ripgrep-16.0.0")
    path = f"{FOLDER.name}/text"
    of_text = text(path)
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        programs = {(who, p): pool.submit(build, f"{who}-{p}", {"rustc": None, "derust": compiler}[who], p) for p in PROCESSORS for who in ("rustc", "derust")}
        programs = {k: v.result() for k, v in programs.items()}
        found = {(who, p, s): pool.submit(search, program, arguments, path) for (who, p), program in programs.items() for s, arguments in SEARCHES.items()}
        found = {k: v.result() for k, v in found.items()}
    known = {}
    if os.path.exists(KNOWN) and "--write" not in sys.argv:
        with open(KNOWN) as f:
            head, *lines = f.read().splitlines()
        if head.split()[-1] != of_text:
            sys.exit(f"searches.py: another text than that of {KNOWN}, as after a new version of rustc: --write")
        known = {tuple(line.split()[:2]): float(line.split()[2]) for line in lines}
    bad, rows = 0, []
    for p in PROCESSORS:
        for s in SEARCHES:
            (right, theirs), (answer, ours) = found["rustc", p, s], found["derust", p, s]
            before = known.get((p, s), ours)
            fault = "WRONG ANSWER" if answer != right else "MORE" if ours > MORE * before else ""
            bad += bool(fault)
            rows.append(f"{p} {s} {ours:.1f} {theirs:.1f}")
            print(f"{fault or 'ok'}: {p} {s}: {ours:.0f} M instructions, {ours / before:.3f} times what it was, {ours / theirs:.2f} times rustc's")
    if "--write" in sys.argv and not bad:
        with open(KNOWN, "w") as f:
            f.write("\n".join([f"processor search derust rustc, in millions of instructions; text {of_text}", *rows]) + "\n")
    print("searches.py:", f"{bad} BAD" if bad else "ok")
    sys.exit(bad != 0)


if __name__ == "__main__":
    main()

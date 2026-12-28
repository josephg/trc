#!/usr/bin/env python3
"""tests/after_errors.py DERUST [-j N] [NAME..]: a build after one that failed is as if nothing had been before (docs/design/engine.md).
A process that stays builds each step of a story, and builds it once more when nothing has changed. After each step a new process does the same: exit code, errors and
programs have to be equal. The steps say what the program prints, or a part of the error. A fault of the engine that is in `KNOWN` is counted and does not fail."""
import argparse
import os
import re
import subprocess
import sys
import tempfile
import threading
import time
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import projects

SECONDS = 60
MAIN = "fn main() { println!(\"{}\", lib::run()); }"
# Each with the options of all crates and its steps: the text of `lib`, or of several files, and what comes of it: ("ok", output) or ("error", text).
# The fns that change have no parameters: only their bodies are read again, and the rest of the process knows what it has made.
DEEP = "pub fn deep<T>(n: u32, x: T) -> u32 { if n == 0 { 0 } else { deep(n - 1, &x) + 1 } }\npub fn run() -> u32 { START }"
WIDE = "pub fn wide<A, B>(n: u32) -> u32 { if n == 0 { 1 } else { wide::<(A, B), u8>(n - 1) + wide::<u8, (B, A)>(n - 1) } }\npub fn run() -> u32 { START }"
FLAT = "pub fn once<T>(x: T) -> T { x }\npub fn all<T: Copy>(x: T) -> u32 { BODY }\npub fn run() -> u32 { all(3u64) }"
SMALL = "pub struct Small<T>(T); impl<T> Small<T> { pub const FITS: u32 = { assert!(size_of::<T>() < 4, \"too large\"); 5 }; }\n"
KEPT = SMALL + "pub fn all<T>(x: T) -> u32 { BODY }\npub fn run() -> u32 { all(3u64) }"
CALLED = SMALL + "#[inline] pub fn low<T>() -> u32 { BODY }\n#[inline] pub fn mid<T>() -> u32 { low::<T>() + 1 }\npub fn high<T>() -> u32 { mid::<T>() * 2 }\npub fn run() -> u32 { high::<u64>() }"
STORIES = {
    "depth": [
        (DEEP.replace("START", "deep(3, 1u8)"), ("error", "reached the recursion limit")),
        (DEEP.replace("START", "4"), ("ok", "4")),
        (DEEP.replace("START", "deep(3, 1u16)"), ("error", "reached the recursion limit")),
        (DEEP.replace("START", "deep(3, 1u8)").replace("&x", "x"), ("ok", "3")),
    ],
    "width": [
        (WIDE.replace("START", "wide::<u8, u8>(3)"), ("error", "reached the recursion limit")),
        (WIDE.replace("START", "wide::<u8, u8>(3)").replace("(A, B), u8", "A, B").replace("u8, (B, A)", "B, A"), ("ok", "8")),
        (WIDE.replace("START", "wide::<u8, u16>(3)"), ("error", "reached the recursion limit")),
        (WIDE.replace("START", "7"), ("ok", "7")),
    ],
    # An instance that names nothing of the program itself.
    "in_the_library": [
        (FLAT.replace("BODY", "once(x); 1"), ("ok", "1")),
        (FLAT.replace("BODY", "once(std::hint::black_box([x; 1 << 60])).len() as u32"), ("error", "too big")),
        (FLAT.replace("BODY", "once(x); 2"), ("ok", "2")),
    ],
    # An error of a constant counts as long as something reached uses it.
    "constant": [
        (KEPT.replace("BODY", "drop(x); Small::<T>::FITS"), ("error", "too large")),
        (KEPT.replace("BODY", "drop(x); 6"), ("ok", "6")),
        (KEPT.replace("BODY", "drop(x); Small::<T>::FITS"), ("error", "too large")),
        (KEPT.replace("BODY", "drop(x); Small::<u8>::FITS"), ("ok", "5")),
    ],
    "constant_below": [
        (CALLED.replace("BODY", "Small::<T>::FITS"), ("error", "too large")),
        (CALLED.replace("BODY", "8"), ("ok", "18")),
        (CALLED.replace("BODY", "9"), ("ok", "20")),
        (CALLED.replace("BODY", "Small::<T>::FITS"), ("error", "too large")),
        (CALLED.replace("BODY", "Small::<u16>::FITS"), ("ok", "12")),
    ],
    # What one crate has right counts, whatever is wrong in another.
    "two_crates": [
        ({"lib": "pub fn run() -> u32 { other::f(1u8) }", "other": "pub fn f<T>(_: T) -> u32 { 1 }"}, ("ok", "1")),
        ({"lib": "pub fn run() -> u32 { other::f(\"a\") + 'c' }", "other": "pub fn f<T>(_: T) -> u32 { 2 }"}, ("error", "E0277")),
        ({"lib": "pub fn run() -> u32 { other::f(\"a\") + 'c' }", "other": "pub fn f<T>(_: T) -> u32 { true }"}, ("error", "mismatched types")),
        ({"lib": "pub fn run() -> u32 { other::f(1u16) }", "other": "pub fn f<T>(_: T) -> u32 { true }"}, ("error", "mismatched types")),
        ({"lib": "pub fn run() -> u32 { other::f(1u16) }", "other": "pub fn f<T>(_: T) -> u32 { 3 }"}, ("ok", "3")),
    ],
    "declarations": [
        ("pub fn run() -> Missing { 1 }", ("error", "cannot find type")),
        ("pub struct Missing(u32); pub fn run() -> u32 { Missing(4).0 }", ("ok", "4")),
        ("pub struct Missing(u32; pub fn run() -> u32 { 4 }", ("error", "unclosed delimiter")),
        ("pub struct S([u8; S::N]); impl S { const N: usize = size_of::<S>(); } pub fn run() -> u32 { 5 }", ("error", "cycle")),
        ("pub struct S(pub [u8; S::N]); impl S { const N: usize = 6; } pub fn run() -> u32 { S::N as u32 }", ("ok", "6")),
    ],
    "linking": [
        ("extern \"C\" { fn nobody_has_this() -> u32; }\npub fn run() -> u32 { unsafe { nobody_has_this() } }", ("error", "nobody_has_this")),
        ("extern \"C\" { fn nobody_has_this() -> u32; }\npub fn run() -> u32 { 9 }", ("ok", "9")),
    ],
    "statics": [
        ("static X: u32 = [1, 2][2]; pub fn run() -> u32 { X }", ("error", "index out of bounds")),
        ("static X: u32 = [1, 2][1]; pub fn run() -> u32 { X }", ("ok", "2")),
    ],
}
# Faults of the engine that depend on chance: all that such a build says, though the program has an error. Only with several threads.
KNOWN = {
    # The check of a library leaves out a body that a program is just reading, and the program leaves the error to the check.
    "nobody tells the error of a body that two came to at once": "project: crate `says` (2) failed: Elsewhere",
}
met = Counter()
OPTIONS = [[], ["-O"], ["-C", "panic=abort"]]


def plan(files, options, at):
    files = files if isinstance(files, dict) else {"lib": files}
    others = [n for n in files if n != "lib"]
    crates = [(n, "lib", [], files[n], None, options) for n in others]
    return projects.plan([*crates, ("lib", "lib", others, files["lib"], None, options), ("says", "bin", ["lib"], MAIN, None, options), ("also", "bin", ["lib"], MAIN, None, options)], at)


def errors(text):
    """What was said, without the places: which of two programs finds an error first is up to the threads, and it may tell another place."""
    return sorted({x for x in re.findall(r"^error.*$", text, re.M) if "aborting due to" not in x})


def says_error(text, wanted, threads):
    """Does a build that has failed say what is wrong? If it is one of `KNOWN` that it does not, that is counted."""
    name = next((name for name, known in KNOWN.items() if threads != "-j1" and text.strip() == known), None)
    if name:
        met[name] += 1
    return bool(name) or wanted in text


def programs(at):
    return {n: (at / f"{n}-{n}").read_bytes() if (at / f"{n}-{n}").exists() else None for n in ("says", "also")}


def remove_programs(at):
    for n in ("says", "also"):
        (at / f"{n}-{n}").unlink(missing_ok=True)


def story(derust, name, options, threads):
    where = f"{name} {' '.join([*options, threads])}"
    with tempfile.TemporaryDirectory() as d:
        at = Path(d)
        text = plan(STORIES[name][0][0], options, at)
        (at / "plan").write_text(text)
        env = {**os.environ, "DERUST_WORLD": str(at / "plan")}
        said = open(at / "said", "w+")
        with subprocess.Popen([derust, "x.rs", threads], env={**env, "DERUST_STAY": "1"}, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=said, text=True) as p:

            def build(ask):
                """The answer of the process that stays, what it said and the programs."""
                # The first build begins by itself, and may have said something already.
                before = len((at / "said").read_bytes()) if ask else 0
                clock = threading.Timer(SECONDS, p.kill)
                clock.start()
                if ask:
                    p.stdin.write("build\n")
                    p.stdin.flush()
                l = p.stdout.readline().split()
                clock.cancel()
                text = (at / "said").read_bytes()[before:].decode(errors="replace")
                return l[1] if l[:1] == ["built"] else "none", text, programs(at)

            try:
                for i, (files, (what, wanted)) in enumerate(STORIES[name]):
                    if i:
                        time.sleep(0.05)
                        plan(files, options, at)
                    tries = []
                    for again in range(2):
                        remove_programs(at)
                        tries.append(build(i or again))
                    remove_programs(at)
                    new = subprocess.run([derust, "x.rs", threads], env=env, capture_output=True, text=True, timeout=SECONDS)
                    made = programs(at)
                    step = f"{where}, step {i}"
                    if (new.returncode == 0) != (what == "ok") or what == "error" and not says_error(new.stderr, wanted, threads) or "internal compiler error" in new.stderr:
                        return f"{step}: a new process ends with {new.returncode}: {new.stderr[-500:]}"
                    if what == "ok":
                        out = subprocess.run([at / "says-says"], capture_output=True, text=True, timeout=10).stdout.strip()
                        if out != wanted:
                            return f"{step}: the program says {out!r}, not {wanted!r}"
                    for n, (code, text, its) in enumerate(tries):
                        which = f"{step}{', once more' * n}"
                        if code != str(new.returncode):
                            return f"{which}: ends with {code} and not {new.returncode}: {text[-500:]}"
                        if what == "ok" and its != made:
                            return f"{which}: other programs than from a new process"
                        # Of two crates with errors one may end before the other has told its own.
                        if what == "error" and (not says_error(text, wanted, threads) if isinstance(files, dict) else errors(text) != errors(new.stderr)):
                            return f"{which}: says other errors than a new process: {errors(text)}, {errors(new.stderr)}"
            finally:
                p.stdin.close()
                try:
                    p.wait(10)
                except subprocess.TimeoutExpired:
                    p.kill()
    return None


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("derust")
    a.add_argument("names", nargs="*")
    a.add_argument("-j", type=int, default=4, help="so many at once")
    o = a.parse_args()
    jobs = [(os.path.abspath(o.derust), name, options, threads) for name in o.names or STORIES for options in OPTIONS for threads in ("-j1", "-j8")]
    with ThreadPoolExecutor(o.j) as pool:
        bad = [x for x in pool.map(lambda x: story(*x), jobs) if x]
    print("\n\n".join(bad))
    for name in KNOWN:
        print(f"known, {met[name]} times: {name}")
    print(f"after_errors: {len(jobs)} stories, {len(bad)} failed")
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()

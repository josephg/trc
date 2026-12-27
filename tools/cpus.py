#!/usr/bin/env python3
"""Which processors have which features, as rustc knows them: writes core/src/cpus.txt, for `-C target-cpu`.

    tools/cpus.py            writes it anew, for the version of rustc that we follow
    tools/cpus.py --table    the well-known ones of x86-64 as a table for docs/design/targets.md

A line: `x` or `a` for the machine, a name, its features. Those that come with another one of the line are left out.
"""
import argparse
import concurrent.futures
import os
import re
import subprocess

import rustversion  # noqa: F401  rustc of the version that we follow

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TARGETS = {"x": "x86_64-unknown-linux-gnu", "a": "aarch64-apple-darwin"}
# More than the levels of the psABI, which leave out what all or nearly all machines of a level have:
# https://lemire.me/blog/2026/12/09/the-x86-64-levels-do-not-match-the-hardware/
PLUS = {
    "x86-64-v2+": ("x86-64-v2", "pclmulqdq aes"),
    "x86-64-v3+": ("x86-64-v3", "pclmulqdq aes"),
    "x86-64-v4+": ("x86-64-v4", "pclmulqdq aes avx512vbmi avx512vbmi2 avx512bitalg avx512vpopcntdq avx512vnni avx512ifma gfni vaes vpclmulqdq"),
}
# Names that rustc takes and does not list.
ALSO = {"x": [], "a": ["apple-m1", "apple-m2", "apple-m3"]}
SHOWN = {
    "Intel, large cores": "core2 nehalem westmere sandybridge ivybridge haswell broadwell skylake skylake-avx512 cascadelake icelake-client tigerlake alderlake sapphirerapids arrowlake graniterapids",
    "Intel, small cores": "silvermont goldmont tremont gracemont sierraforest",
    "AMD": "btver1 btver2 bdver1 bdver2 bdver4 znver1 znver2 znver3 znver4 znver5",
}
COLUMNS = ["x86-64-v2", "x86-64-v2+", "x86-64-v3", "x86-64-v3+", "x86-64-v4", "x86-64-v4+", "popcnt", "pclmulqdq", "aes", "avx", "avx2", "fma", "sha", "avx512f", "avx512vbmi2", "gfni"]


def rustc(*arguments):
    return subprocess.run(["rustc", *arguments], capture_output=True, text=True, check=True, env={**os.environ, "RUSTC_BOOTSTRAP": "1"}).stdout


def features(target, cpu):
    text = rustc("--print", "cfg", "--target", target, "-C", f"target-cpu={cpu}")
    return set(re.findall(r'^target_feature="(.*)"$', text, re.M)) - {"crt-static"}


def all_cpus(letter):
    """name -> features"""
    target = TARGETS[letter]
    names = [line.split()[0] for line in rustc("--print", "target-cpus", "--target", target).splitlines()[1:] if line.strip()]
    names = [n for n in names if n != "native"] + ALSO[letter]
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        cpus = dict(zip(names, pool.map(lambda n: features(target, n), names)))
    if letter == "x":
        for name, (level, more) in PLUS.items():
            cpus[name] = with_implied("x", cpus[level] | set(more.split()))
    return cpus


def table():
    """What our compiler knows of a feature: letter and name -> what comes with it."""
    with open(f"{ROOT}/core/src/target_features.txt") as f:
        lines = [line.split() for line in f]
    return {(w[0], w[1]): w[3:] for w in lines if len(w) > 2}


def with_implied(letter, names):
    known, done, wait = table(), set(), list(names)
    while wait:
        n = wait.pop()
        if n not in done:
            done.add(n)
            wait += known.get((letter, n), [])
    return done


def write():
    known = table()
    lines = []
    for letter in TARGETS:
        base = features(TARGETS[letter], "generic" if letter == "a" else "x86-64")
        for name, has in sorted(all_cpus(letter).items()):
            has = {f for f in has if (letter, f) in known} - base
            implied = {i for f in has for i in with_implied(letter, [f]) - {f}}
            lines.append(" ".join([letter, name, *sorted(has - implied)]))
    with open(f"{ROOT}/core/src/cpus.txt", "w") as f:
        f.write("\n".join(lines) + "\n")
    print(len(lines), "processors")


def show():
    cpus = all_cpus("x")
    print("| | " + " | ".join(c.removeprefix("x86-64-") for c in COLUMNS) + " |\n|" + "---|" * (len(COLUMNS) + 1))
    for group, names in SHOWN.items():
        print(f"| **{group}** |" + " |" * len(COLUMNS))
        for n in names.split():
            fits = [cpus[c] <= cpus[n] if c in cpus else c in cpus[n] for c in COLUMNS]
            print(f"| `{n}` | " + " | ".join("x" if f else "" for f in fits) + " |")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--table", action="store_true")
    show() if parser.parse_args().table else write()


if __name__ == "__main__":
    main()

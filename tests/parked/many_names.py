#!/usr/bin/env python3
"""tests/many_names.py COMPILER: programs with so many names that the table of names (`Syms`, lex.rs) has to grow, once or twice.

It grows between the pieces of work of the threads, by what is in it and not by the names of the library. Each program adds up numbers
from fns with names of their own, in one file or in nine, compiled by one thread and by eight in several orders."""
import os
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

# It holds 4096 names, then 8 times as many, and grows when three quarters are taken.
NAMES = [2500, 3000, 3150, 4200, 23000, 24500, 25500, 33000]


def write(folder, names, files):
    """Writes a program with about `names` names in `files` modules; returns what it prints."""
    each = names // files // 3 + 1
    for k in range(files):
        fns = "".join(f"pub fn name_{k}_{i}(arg_{i}_{k}: u64) -> u64 {{ let loc_{k}x{i} = arg_{i}_{k} + {i}; loc_{k}x{i} }}\n" for i in range(each))
        total = " + ".join(f"name_{k}_{i}(1)" for i in range(each))
        with open(f"{folder}/m{k}.rs", "w") as f:
            f.write(f"{fns}pub fn all() -> u64 {{ {total} }}\n")
    with open(f"{folder}/main.rs", "w") as f:
        f.write("".join(f"mod m{k};\n" for k in range(files)))
        f.write('fn main() { println!("{}", ' + " + ".join(f"m{k}::all()" for k in range(files)) + "); }\n")
    return str(files * sum(1 + i for i in range(each)))


def check(compiler, names, files, threads, order):
    """What is wrong with that program, or None."""
    with tempfile.TemporaryDirectory() as folder:
        want = write(folder, names, files)
        env = dict(os.environ, DERUST_STRICT="1", **({"DERUST_JITTER": str(order)} if order else {}))
        what = f"{names} names, {files} files, -j{threads}, order {order}"
        done = subprocess.run([compiler, f"{folder}/main.rs", "-o", f"{folder}/main", f"-j{threads}"], env=env, capture_output=True, text=True, errors="replace", timeout=120)
        if done.returncode:
            return f"{what}: exit {done.returncode}\n{done.stderr[-600:]}"
        ran = subprocess.run([f"{folder}/main"], capture_output=True, text=True, timeout=20)
        if ran.returncode or ran.stdout.strip() != want:
            return f"{what}: exit {ran.returncode}, {ran.stdout.strip()[:80]} in place of {want}"
    return None


def main():
    compiler = os.path.abspath(sys.argv[1])
    cases = [(names, files, threads, order) for names in NAMES for files in (1, 9) for threads, order in ((1, 0), (8, 0), (8, 1))]
    with ThreadPoolExecutor(4) as pool:
        bad = [x for x in pool.map(lambda case: check(compiler, *case), cases) if x]
    for x in bad:
        print("BAD", x)
    print(f"many_names: {len(cases)} programs, {len(bad)} bad")
    sys.exit(bool(bad))


main()

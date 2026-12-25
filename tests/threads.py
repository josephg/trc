#!/usr/bin/env python3
"""tests/threads.py COMPILER : without -j a small source that uses much of the library is linked by several threads, and the
program has the same bytes with any number of them.

The number of threads came from the size of the source alone, so that the link of nearly every program with dependencies had one.

And tables that are large are made once for each thread, not for each question: a set of them was made for each type with default
parameters in the names of fns, and for each fn that was only asked what its `impl Trait` is, which was a tenth of the time."""
import os
import re
import subprocess
import sys
import tempfile
import time

SOURCE = """use std::collections::{BTreeMap, HashMap};
fn main() {
    let mut m: HashMap<String, Vec<u64>> = HashMap::new();
    for w in std::env::args() { m.entry(w).or_default().push(1); }
    println!("{:?} {:?}", m.into_iter().collect::<BTreeMap<_, _>>(), std::fs::read_dir("/").map(|l| l.count()));
}
"""


FNS = 200
TYPES = "pub struct Two<T, U = u8>(T, U);\nfn f<T>(x: &T) -> *const T { x }\nfn main() {\n" + "".join(
    f"    f(&Two([0u8; {i}], 0u8));\n" for i in range(FNS)) + "}\n"


def compiled(compiler, directory, options, **more):
    """The program's bytes and what --time says."""
    command = [compiler, f"{directory}/a.rs", "-o", f"{directory}/a", "--std", "real", "--time", *options]
    done = subprocess.run(command, capture_output=True, text=True, timeout=120, env=dict(os.environ, SUBT="1", **more))
    if done.returncode != 0:
        sys.exit(f"FAIL threads: {' '.join(options)}: {done.stderr[-600:]}")
    with open(f"{directory}/a", "rb") as f:
        return f.read(), done.stderr


def tables(compiler, directory):
    """How many sets of tables (`Fx`) a program with many types in the names of its fns takes with one thread."""
    with open(f"{directory}/a.rs", "w") as f:
        f.write(TYPES)
    found = re.search(r"(\d+) sets of tables", compiled(compiler, directory, ["-g", "-j", "1"])[1])
    return int(found[1]) if found else sys.exit("FAIL threads: SUBT=1 does not say how many sets of tables there were")


def without_one(compiler, directory, whole):
    """At the end the workers give the memory back. If one of them never comes, the compiler must end all the same, soon and with the same program."""
    start = time.monotonic()
    program, said = compiled(compiler, directory, ["-g", "-j", "8"], STUCK="1")
    if program != whole or "a worker did not come" not in said or time.monotonic() - start > 20:
        sys.exit("FAIL threads: a worker that does not come at the end")


def main():
    compiler = os.path.abspath(sys.argv[1])
    with tempfile.TemporaryDirectory() as directory:
        with open(f"{directory}/a.rs", "w") as f:
            f.write(SOURCE)
        for more in (["-g"], ["-g", "-O"], []):
            first, said = compiled(compiler, directory, more)
            found = re.search(r"(\d+) threads", said)
            if "-g" in more and (not found or int(found[1]) < 2):
                sys.exit(f"FAIL threads: linked by {found[1] if found else '?'} without -j, options {more}")
            for n in ("1", "2", "3", "8"):
                if compiled(compiler, directory, [*more, "-j", n])[0] != first:
                    sys.exit(f"FAIL threads: other bytes with -j {n} {' '.join(more)}")
        if sys.platform == "linux":
            without_one(compiler, directory, compiled(compiler, directory, ["-g", "-j", "8"])[0])
        made = tables(compiler, directory)
        if made > FNS // 4:
            sys.exit(f"FAIL threads: {made} sets of tables for {FNS} fns")
    print(f"threads ok, {made} sets of tables")


if __name__ == "__main__":
    main()

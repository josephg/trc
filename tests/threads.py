#!/usr/bin/env python3
"""tests/threads.py COMPILER : without -j a small source that uses much of the library is linked by several threads, and the
program has the same bytes with any number of them.

The number of threads came from the size of the source alone, so that the link of nearly every program with dependencies had one.

The memory that a compilation takes has a limit, counted in pages: a table of all symbols was made anew for each type in the names of
fns and for each body that was only asked for its opaque types, which was a tenth of the time."""
import os
import re
import resource
import subprocess
import sys
import tempfile

SOURCE = """use std::collections::{BTreeMap, HashMap};
fn main() {
    let mut m: HashMap<String, Vec<u64>> = HashMap::new();
    for w in std::env::args() { m.entry(w).or_default().push(1); }
    println!("{:?} {:?}", m.into_iter().collect::<BTreeMap<_, _>>(), std::fs::read_dir("/").map(|l| l.count()));
}
"""


PAGES = 1


def compiled(compiler, directory, options):
    """The program's bytes and what --time says."""
    command = [compiler, f"{directory}/a.rs", "-o", f"{directory}/a", "--std", "real", "--time", *options]
    done = subprocess.run(command, capture_output=True, text=True, timeout=120)
    if done.returncode != 0:
        sys.exit(f"FAIL threads: {' '.join(options)}: {done.stderr[-600:]}")
    with open(f"{directory}/a", "rb") as f:
        return f.read(), done.stderr


def pages(compiler, directory):
    """How many pages of memory one compilation with one thread asks for."""
    before = resource.getrusage(resource.RUSAGE_CHILDREN).ru_minflt
    compiled(compiler, directory, ["-g", "-j", "1"])
    return resource.getrusage(resource.RUSAGE_CHILDREN).ru_minflt - before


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
        used = pages(compiler, directory)
        if used > PAGES:
            sys.exit(f"FAIL threads: {used} pages of memory, more than {PAGES}")
    print(f"threads ok, {used} pages of memory")


if __name__ == "__main__":
    main()

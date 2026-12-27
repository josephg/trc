#!/usr/bin/env python3
"""tests/threads.py COMPILER : without -j a small source that uses much of the library is linked by several threads, and the
program has the same bytes with any number of them.

The number of threads came from the size of the source alone, so that the link of nearly every program with dependencies had one.

And tables that are large are made once for each thread, not for each question: a set of them was made for each type with default
parameters in the names of fns, and for each fn that was only asked what its `impl Trait` is, which was a tenth of the time."""
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

import projects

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


# Lets so many threads start and refuses the others, as the system does when it has no memory for them.
FEW = """#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <pthread.h>
#include <stdlib.h>
int pthread_create(pthread_t *t, const pthread_attr_t *a, void *(*f)(void *), void *x) {
  static int n; int (*real)(pthread_t *, const pthread_attr_t *, void *(*)(void *), void *) = dlsym(RTLD_NEXT, "pthread_create");
  return __sync_fetch_and_add(&n, 1) < atoi(getenv("SO_MANY")) ? real(t, a, f, x) : EAGAIN;
}
"""


def few(compiler, directory, whole):
    """The system may refuse more threads: then all is done by those that there are."""
    with open(f"{directory}/few.c", "w") as f:
        f.write(FEW)
    subprocess.run(["cc", "-shared", "-fPIC", "-o", f"{directory}/few.so", f"{directory}/few.c", "-ldl"], check=True)
    crates = projects.PROJECTS["own_checks"]
    at = pathlib.Path(directory, "project")
    at.mkdir()
    (at / "plan").write_text(projects.plan(crates, at))
    for many in ("1", "2", "5"):
        less = dict(LD_PRELOAD=f"{directory}/few.so", SO_MANY=many)
        program, said = compiled(compiler, directory, ["-g", "-j", "8"], **less)
        if program != whole or "cannot start another thread" not in said:
            sys.exit(f"FAIL threads: with {many} threads of 8: {said[-300:]}")
        done = subprocess.run([compiler, "x.rs", "-j8"], env=dict(os.environ, DERUST_WORLD=str(at / "plan"), **less), capture_output=True, text=True, timeout=120)
        if done.returncode != 0 or "cannot start another thread" not in done.stderr:
            sys.exit(f"FAIL threads: a project with {many} threads of 8: exit {done.returncode}, {done.stderr[-300:]}")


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
        if sys.platform == "linux" and shutil.which("cc"):
            few(compiler, directory, compiled(compiler, directory, ["-g", "-j", "8"])[0])
        made = tables(compiler, directory)
        if made > FNS // 4:
            sys.exit(f"FAIL threads: {made} sets of tables for {FNS} fns")
    print(f"threads ok, {made} sets of tables")


if __name__ == "__main__":
    main()

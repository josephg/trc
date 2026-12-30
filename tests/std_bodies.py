#!/usr/bin/env python3
"""std_bodies.py DERUST [TARGET..]: which bodies of the library the compiler can't read. Such a fn stops the program with its name when it is called.
None may be there but those of LEFT, all of which only unstable features reach. Makes the library anew for each target."""
import os
import re
import subprocess
import sys
import tempfile

sys.path.append(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools"))
from stdpack import TARGETS

LEFT = [
    (r"core::core_arch::aarch64::sve", "SVE: vectors of a length that only the processor knows"),
    (r"\(llvm\.x86\.t\w+\.internal\)", "AMX with tiles that the compiler has to choose"),
    (r"\(llvm\.wasm\.memory\.atomic\.\w+\)", "threads on wasm"),
]


def main():
    compiler, *targets = sys.argv[1:]
    bad = 0
    for target in targets or TARGETS:
        with tempfile.TemporaryDirectory() as cache:
            environment = dict(os.environ, DERUST_CACHE=cache, STD_CORE="1")
            done = subprocess.run([os.path.abspath(compiler), "--make-std", target], env=environment, capture_output=True, text=True, errors="replace")
        found = set(re.findall(r"core: (std .*)", done.stderr))
        new = sorted(line for line in found if not any(re.search(pattern, line) for pattern, _ in LEFT))
        print(*new[:20], sep="\n", end="\n" if new else "")
        if done.returncode:
            print(done.stderr[-2000:])
        bad += len(new) + (done.returncode != 0)
        print(f"{target}: {len(found) - len(new)} bodies left out as known, {len(new)} new")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())

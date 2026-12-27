#!/usr/bin/env python3
"""Compares `mca --plain` with llvm-mca-20: the cycles of 100 rounds have to be the same to the last one (Linux, LLVM 20).

    tools/compare.py MCA FILE..      MCA is the built command; FILE as `read_loops` in llvm.py reads it, or from `mca loops`"""
import collections
import sys

import llvm

CPUS = ["haswell", "skylake", "icelake-client", "alderlake", "znver2", "znver3", "znver4"]
ROUNDS = 100


def main():
    command, files = sys.argv[1], sys.argv[2:]
    loops = {}
    for file in files:
        loops |= llvm.read_loops(file)
    codes = sorted({code for some in loops.values() for code in some})
    text = dict(zip(codes, llvm.disassemble(codes)))
    # LLVM encodes some texts otherwise than they were, and then as another instruction: both get the same.
    known = [x for x in codes if text[x]]
    again = dict(zip(known, llvm.assemble([text[x] for x in known])))
    texts = {name: [text[x] for x in some] for name, some in loops.items() if all(text[x] for x in some)}
    is_jump = lambda text: text.startswith(("j", "loop"))
    lines = "".join(f"{name} {'.'.join(x if is_jump(text[x]) else again[x] for x in loops[name])}\n" for name in texts)
    ours = collections.defaultdict(dict)
    for line in llvm.run([command, "batch", "--plain", "--rounds", str(ROUNDS), "--cpu", ",".join(CPUS)], lines).splitlines():
        name, cpu, *rest = line.split()
        if len(rest) == 2:
            ours[cpu][name] = int(rest[1])
        elif cpu == "-":
            print(f"not decoded: {name}: {' '.join(rest)}")
    failed = False
    for cpu in CPUS:
        theirs = llvm.mca({name: texts[name] for name in ours[cpu]}, cpu, ROUNDS)
        missing = [name for name in ours[cpu] if name not in theirs]
        wrong = {name: (ours[cpu][name], cycles) for name, cycles in theirs.items() if ours[cpu][name] != cycles}
        print(f"{cpu}: {len(theirs)} loops, {len(theirs) - len(wrong)} the same, {len(missing)} only here")
        failed |= bool(wrong)
        for name, (own, other) in sorted(wrong.items(), key=lambda x: len(texts[x[0]]))[:4]:
            print(f"    {name}: {own}, llvm-mca {other}: {'; '.join(texts[name])[:600]}".replace("\t", " "))
    sys.exit(failed)


main()

#!/usr/bin/env python3
"""tests/forms.py COMPILER : is there an instruction of SSE where the high halves of the vector registers may be in use?

On a Zen 3 or a Haswell each change between the two forms costs about 100 cycles, on newer processors a wait: docs/research/cpu-costs.md. A search of
ripgrep took 14 times as long for it on a Zen 3, and 8 % longer on a Zen 4, so it is easily missed by timing. This looks through finished code and runs
nothing: on each way through a fn, are the high halves in use, from the first write to a ymm to the next `vzeroupper`? x86-64 with objdump."""
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
PROGRAMS = ["../bench/runtime/find.rs", "run_linux/vector_same.rs", "run_linux/vector_signs.rs", "run_opt/vectors.rs"]
PROCESSORS = ["x86-64", "x86-64-v3", "x86-64-v3+"]
LINE = re.compile(r"^\s*([0-9a-f]+):\t(\S+)\s*(.*)$")


class Instruction:
    def __init__(self, address, name, operands):
        self.address, self.name, self.operands = address, name, operands.split("#")[0].strip()
        self.uses_high = "%ymm" in self.operands and self.name.startswith("v")
        # `v` begins the names of the form of AVX, and of nothing else that has these registers.
        self.is_old = "%xmm" in self.operands and not self.name.startswith("v")
        self.cleans = self.name in ("vzeroupper", "vzeroall")
        self.leaves = self.name.startswith(("ret", "jmp", "ud2", "hlt"))
        target = re.match(r"([0-9a-f]+)\b", self.operands) if self.name.startswith("j") else None
        self.target = int(target[1], 16) if target else None


def functions(text):
    """(name, instructions) of each fn."""
    for part in re.split(r"^[0-9a-f]+ <", text, flags=re.M)[1:]:
        name, _, body = part.partition(">:\n")
        yield name, [Instruction(int(m[1], 16), m[2], m[3]) for m in map(LINE.match, body.splitlines()) if m]


def mixed(instructions):
    """Those in the old form that are reached with high halves in use."""
    place = {ins.address: n for n, ins in enumerate(instructions)}
    dirty, todo = set(), []
    for n, ins in enumerate(instructions):
        if ins.uses_high:
            todo.append(n)
    found, after = set(), set()
    while todo:
        n = todo.pop()
        if n in after:
            continue
        after.add(n)
        ins = instructions[n]
        # What a call leaves is clean: whoever returns tidies up.
        if ins.cleans or ins.name.startswith("call"):
            continue
        ways = [] if ins.leaves else [n + 1]
        if ins.target in place:
            ways.append(place[ins.target])
        for way in ways:
            if way < len(instructions) and way not in dirty:
                dirty.add(way)
                if instructions[way].is_old:
                    found.add(way)
                todo.append(way)
    return [instructions[n] for n in sorted(found)]


def main():
    compiler = os.path.abspath(sys.argv[1])
    if platform.machine() != "x86_64" or not shutil.which("objdump"):
        return print("forms.py: only on x86-64 with objdump")
    bad = looked = 0
    with tempfile.TemporaryDirectory() as folder:
        for program in PROGRAMS:
            for processor in PROCESSORS:
                out = f"{folder}/program"
                subprocess.run([compiler, "-O", "-g", "-C", f"target-cpu={processor}", "--edition", "2021", f"{HERE}/{program}", "-o", out], check=True, capture_output=True, env={**os.environ, "RUSTC_BOOTSTRAP": "1"})
                text = subprocess.run(["objdump", "-d", "--no-show-raw-insn", out], capture_output=True, text=True, check=True).stdout
                for name, instructions in functions(text):
                    looked += any(i.uses_high for i in instructions)
                    wrong = mixed(instructions)
                    if wrong:
                        bad += len(wrong)
                        print(f"{program} {processor}: {name}: {len(wrong)} times SSE with high halves in use, first at {wrong[0].address:x}: {wrong[0].name} {wrong[0].operands}")
    if not looked:
        sys.exit("forms.py: no fn with vectors of 32 bytes found, so nothing was looked at")
    print("forms.py:", f"{bad} BAD" if bad else "ok", f"({looked} fns with 32 bytes)")
    sys.exit(bad != 0)


if __name__ == "__main__":
    main()

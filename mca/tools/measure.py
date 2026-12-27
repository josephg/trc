#!/usr/bin/env python3
"""Measures loops on this machine, and compares that with our estimates and those of llvm-mca-20 (Linux, x86-64, LLVM 20).

    tools/measure.py lines FILE.. > LINES              what measure.c reads
    ON=MACHINE quiet measure < LINES > TIMES           measure.c, built. Only this needs a machine for itself; times of different
                                                       processors are never compared: note which one it was
    tools/measure.py table CPU TIMES FILE.. > TABLE    what was measured, what llvm-mca says for CPU, and the code
    tools/measure.py judge MCA CPU TABLE..             MCA is the built command; this one works on any machine

FILE as `read_loops` in llvm.py reads it, or from `mca loops`; then the jump at the end is taken off, and any in between leave a
loop out. All get `dec` and `jne` with a register that is free. Every third loop by its number is counted apart, as held back.
That is no clean test: their errors were seen while the rules were made. For one, take loops that nobody has looked at."""
import re
import subprocess
import sys

import llvm

# By number, as in the machine code; the first that a loop does not use is the counter.
NAMES = [("rax", "eax", "ax", "al", "ah"), ("rcx", "ecx", "cx", "cl", "ch"), ("rdx", "edx", "dx", "dl", "dh"), ("rbx", "ebx", "bx", "bl", "bh"),
         ("rsp", "esp", "sp", "spl"), ("rbp", "ebp", "bp", "bpl"), ("rsi", "esi", "si", "sil"), ("rdi", "edi", "di", "dil"),
         *((f"r{n}", f"r{n}d", f"r{n}w", f"r{n}b") for n in range(8, 16))]
COUNTERS = [15, 14, 13, 12, 11, 10, 9, 8, 5, 3, 7, 6]
# They use registers that their text does not name, need the kernel, or would leave the loop.
HIDDEN = re.compile(r"^(rep|lock|cpuid|syscall|xgetbv|rdtsc|call|ret|leave|enter|loop|j|cld|std|v?maskmov|fx|xsave|xrstor|v?ldmxcsr|ud|int|hlt|out|in[bwls]\b)")


def complete(loops):
    """With the end of the loop. By name: number of the counter and the codes."""
    codes = sorted({code for some in loops.values() for code in some})
    text = dict(zip(codes, llvm.disassemble(codes)))
    found = {}
    for name, some in loops.items():
        texts = [text[x] or "ud2" for x in some]
        if texts[-1].startswith("j") and some[-1][2:] != "00":
            some, texts = some[:-1], texts[:-1]
        if any(HIDDEN.match(x) and not code.endswith("00") for x, code in zip(texts, some)):
            continue
        used = set(re.findall(r"%(\w+)", " ".join(texts)))
        if any(re.match(r"(mul|div|idiv|cqto|cltd|imul\w? %\w+$|imul\w? [^,]*\)$)", x) for x in texts):
            used |= {"rax", "rdx"}
        counter = next((n for n in COUNTERS if not used & set(NAMES[n])), None)
        if counter is None or not some:
            continue
        ending = f"{0x48 | counter >> 3:02x}ff{0xc8 | counter & 7:02x}"
        size = sum(len(x) for x in some) // 2 + 3
        jump = f"75{256 - size - 2:02x}" if size <= 126 else "0f85" + (2 ** 32 - size - 6).to_bytes(4, "little").hex()
        found[name] = counter, [*some, ending, jump]
    return found


def read(files):
    loops = {}
    for file in files:
        loops |= complete(llvm.read_loops(file))
    return loops


def lines(files):
    for name, (counter, codes) in read(files).items():
        print(name, counter, "".join(codes))


def table(cpu, times, files):
    loops, measured = read(files), {}
    for line in open(times):
        name, *rest = line.split()
        if len(rest) == 1:
            measured[name] = rest[0]
    codes = sorted({code for name in measured for code in loops[name][1]})
    text = dict(zip(codes, llvm.disassemble(codes)))
    texts = {name: [text[x] for x in loops[name][1]] for name in measured if all(text[x] for x in loops[name][1])}
    # The difference of many rounds and half as many, so that the start and the end do not count.
    full, half = llvm.mca(texts, cpu, 200), llvm.mca(texts, cpu, 100)
    print(f"# Cycles per round, measured on {cpu} by tools/measure.py: loop, measured, llvm-mca-20, code")
    for name, (_, codes) in loops.items():
        theirs = f"{(full[name] - half[name]) / 100:.2f}" if name in full and name in half else "-"
        print(name, measured.get(name, "-"), theirs, ".".join(codes))


def judge(command, cpu, tables):
    rows, codes, number = [], [], 0
    for path in tables:
        for line in open(path):
            if line.startswith("#"):
                continue
            number += 1
            name, real, theirs, code = line.split()
            if "-" not in (real, theirs) and float(real) > 0.4:
                rows.append([name, float(real), None, float(theirs), number % 3 == 0])
                codes.append(f"{name} {code}\n")
    ours = {}
    for line in subprocess.run([command, "batch", "--cpu", cpu], input="".join(codes), capture_output=True, text=True).stdout.splitlines():
        name, _, *rest = line.split()
        if len(rest) == 2:
            ours[name] = float(rest[0])
    rows = [(name, real, ours[name], theirs, held) for name, real, _, theirs, held in rows if name in ours]
    error = lambda real, guess: abs(guess - real) / real
    print(f"{'':42}{'measured':>9}{'ours':>9}{'llvm-mca':>9}")
    for name, real, own, other, held in sorted(rows, key=lambda x: -error(x[1], x[2])):
        print(f"{name[:41]:42}{real:9.2f}{own:9.2f}{other:9.2f}{100 * error(real, own):6.0f} %{100 * error(real, other):6.0f} %  {'held back' if held else ''}")
    for title, some in (("all", rows), ("held back", [x for x in rows if x[4]]), ("others", [x for x in rows if not x[4]])):
        if some:
            mean = lambda column: 100 * sum(error(x[1], x[column]) for x in some) / len(some)
            near = lambda column: 100 * sum(error(x[1], x[column]) <= 0.1 for x in some) / len(some)
            print(f"{title}, {len(some)} loops: mean error {mean(2):.1f} %, llvm-mca {mean(3):.1f} %; within 10 %: {near(2):.0f} %, llvm-mca {near(3):.0f} %")
    print(f"{number - len(rows)} of {number} loops could not be measured or estimated")


def main():
    command, *rest = sys.argv[1:] or [""]
    if command == "lines" and rest:
        lines(rest)
    elif command == "table" and len(rest) > 2:
        table(rest[0], rest[1], rest[2:])
    elif command == "judge" and len(rest) > 2:
        judge(rest[0], rest[1], rest[2:])
    else:
        sys.exit(__doc__)


main()

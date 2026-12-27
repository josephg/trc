#!/usr/bin/env python3
"""Measures loops on this machine, and compares that with our estimates and those of llvm-mca-20 (Linux, x86-64, LLVM 20).

    tools/measure.py run MEASURE FILE.. > TIMES      MEASURE: measure.c, built. Alone on the machine, or it is worth nothing
    tools/measure.py judge MCA CPU TIMES FILE..      MCA is the built command, CPU as it calls this machine

FILE as `read_loops` in llvm.py reads it, or from `mca loops`; then the jump at the end is taken off, and any in between leave a
loop out. All get `dec` and `jne` with a register that is free. Every third loop by its number is held back: nothing was fitted to these."""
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


def run(command, files):
    lines = "".join(f"{name} {counter} {''.join(codes)}\n" for name, (counter, codes) in read(files).items())
    done = subprocess.run([command], input=lines, stdout=subprocess.PIPE, text=True)
    print(done.stdout, end="")
    sys.exit(done.returncode)


def judge(command, cpu, times, files):
    loops, measured = read(files), {}
    for line in open(times):
        name, *rest = line.split()
        if len(rest) == 1 and float(rest[0]) > 0.4 and name in loops:
            measured[name] = float(rest[0])
    lines = "".join(f"{name} {'.'.join(loops[name][1])}\n" for name in measured)
    ours = {}
    for line in llvm.run([command, "batch", "--cpu", cpu], lines).splitlines():
        name, _, *rest = line.split()
        if len(rest) == 2:
            ours[name] = float(rest[0])
    codes = sorted({code for name in ours for code in loops[name][1]})
    text = dict(zip(codes, llvm.disassemble(codes)))
    texts = {name: [text[x] for x in loops[name][1]] for name in ours if all(text[x] for x in loops[name][1])}
    # The difference of many rounds and half as many, so that the start and the end do not count.
    full, half = llvm.mca(texts, cpu, 200), llvm.mca(texts, cpu, 100)
    theirs = {name: (full[name] - half[name]) / 100 for name in full if name in half}
    rows = [(name, measured[name], ours[name], theirs[name]) for name in measured if name in theirs]
    error = lambda real, guess: abs(guess - real) / real
    numbers = {name: n for n, name in enumerate(loops, 1)}
    print(f"{'':42}{'measured':>9}{'ours':>9}{'llvm-mca':>9}")
    for name, real, own, other in sorted(rows, key=lambda x: -error(x[1], x[2])):
        held = "held back" if numbers[name] % 3 == 0 else ""
        print(f"{name[:41]:42}{real:9.2f}{own:9.2f}{other:9.2f}{100 * error(real, own):6.0f} %{100 * error(real, other):6.0f} %  {held}")
    for title, some in (("all", rows), ("held back", [x for x in rows if numbers[x[0]] % 3 == 0]), ("others", [x for x in rows if numbers[x[0]] % 3])):
        if some:
            mean = lambda column: 100 * sum(error(x[1], x[column]) for x in some) / len(some)
            near = lambda column: 100 * sum(error(x[1], x[column]) <= 0.1 for x in some) / len(some)
            print(f"{title}, {len(some)} loops: mean error {mean(2):.1f} %, llvm-mca {mean(3):.1f} %; within 10 %: {near(2):.0f} %, llvm-mca {near(3):.0f} %")
    print(f"{len(loops) - len(rows)} loops could not be measured or estimated")


def main():
    if len(sys.argv) > 3 and sys.argv[1] == "run":
        run(sys.argv[2], sys.argv[3:])
    elif len(sys.argv) > 5 and sys.argv[1] == "judge":
        judge(sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5:])
    else:
        sys.exit(__doc__)


main()

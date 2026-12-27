#!/usr/bin/env python3
"""Writes loops that show what single instructions cost: `NAME.each`, many that do not depend on each other, and `NAME.after-N`,
where each waits for the last one through its operand N. For tools/measure.py, and so for corrections of LLVM's numbers.

    tools/micro.py MCA COUNT FILE.. > micro.txt      MCA is the built command. Takes the COUNT most frequent instructions of FILE,
                                                     as `mca loops` writes them (Linux, LLVM 20)"""
import collections
import re
import sys

import llvm

COPIES = 10
INTEGERS = [("rax", "eax", "ax", "al"), ("rbx", "ebx", "bx", "bl"), ("rdx", "edx", "dx", "dl"), ("rbp", "ebp", "bp", "bpl"), ("r8", "r8d", "r8w", "r8b"),
            ("r9", "r9d", "r9w", "r9b"), ("r10", "r10d", "r10w", "r10b"), ("r11", "r11d", "r11w", "r11b"), ("r12", "r12d", "r12w", "r12b"), ("r13", "r13d", "r13w", "r13b")]
SOURCE = ("r14", "r14d", "r14w", "r14b")
LEFT_OUT = re.compile(r"(j|call|ret|push|pop|div|idiv|rep|lock|leave|nop|ud2|xchg|cmpxchg|xadd|mul |mulq|cqto|cltd|prefetch|s?fence|loop|vzero|endbr|cltq|cwtl|v?maskmov|vp?gather|k|f|emms|imulq? %\w+$)")


def split(text):
    """The name and the operands."""
    name, _, rest = text.replace("\t", " ").partition(" ")
    operands, depth, start = [], 0, 0
    for at, sign in enumerate(rest):
        depth += (sign == "(") - (sign == ")")
        if sign == "," and not depth:
            operands.append(rest[start:at].strip())
            start = at + 1
    return name, [x for x in [*operands, rest[start:].strip()] if x]


def kind(operand):
    """Class of a register, and its width; or None."""
    if match := re.fullmatch(r"%([xyz])mm\d+", operand):
        return match[1]
    name = operand.removeprefix("%")
    if operand.startswith("%") and name != "cl":
        for size, width in enumerate(("r64", "r32", "r16", "r8")):
            if re.fullmatch((r"r[a-z][a-z]|r\d+", r"e[a-z][a-z]|r\d+d", r"[a-ds][xpi]|r\d+w|[bd][pi]", r"[a-d]l|[bsd][pi]l|r\d+b")[size], name):
                return width
    return None


def register(of, number):
    """The one with this number for results, or the one that is only read."""
    if of in "xyz":
        return f"%{of}mm{15 if number is None else number}"
    names = SOURCE if number is None else INTEGERS[number]
    return "%" + names[("r64", "r32", "r16", "r8").index(of)]


def loops_of(text):
    name, operands = split(text)
    kinds = [kind(x) for x in operands]
    if LEFT_OUT.match(text) or not operands or any(k is None and "%" in x and "(" not in x and x != "%cl" for k, x in zip(kinds, operands)):
        return
    place = lambda n: f"{n * 32}(%rsi)"
    is_store = "(" in operands[-1]
    each = []
    for copy in range(COPIES):
        parts = []
        for at, (of, operand) in enumerate(zip(kinds, operands)):
            is_result = at == len(operands) - 1
            parts.append(place(copy % 4) if "(" in operand and not name.startswith("lea") else re.sub(r"%\w+", "%r14", operand) if "(" in operand else
                         operand if of is None else register(of, copy if is_result else None))
        each.append(f"{name} {', '.join(parts)}")
    yield "each", each
    if is_store or kinds[-1] is None:
        return
    for at, of in enumerate(kinds[:-1]):
        if of and (of in "xyz") == (kinds[-1] in "xyz"):
            parts = [x if k is None else register(k, 0 if n in (at, len(kinds) - 1) else None) for n, (k, x) in enumerate(zip(kinds, operands))]
            parts = [place(0) if "(" in x else x for x in parts]
            yield f"after-{at + 1}", [f"{name} {', '.join(parts)}"] * 4


def main():
    command, count, files = sys.argv[1], int(sys.argv[2]), sys.argv[3:]
    seen = collections.Counter(code for file in files for some in llvm.read_loops(file).values() for code in some)
    names, sample = collections.Counter(), {}
    for line in llvm.run([command, "decode"], "\n".join(seen) + "\n").splitlines():
        code, length, name, *_ = line.split()
        if length != "-":
            names[name] += seen[code]
            sample.setdefault(name, code)
    chosen = [name for name, _ in names.most_common(count)]
    texts = dict(zip(chosen, llvm.disassemble([sample[x] for x in chosen])))
    found = {f"{name}.{what}": lines for name, text in texts.items() if text for what, lines in loops_of(text)}
    for name, lines in found.items():
        try:
            print(name, ".".join(llvm.assemble(lines)))
        except SystemExit:
            print(f"# not for the assembler: {name}: {lines[0]}")


main()

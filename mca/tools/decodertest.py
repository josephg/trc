#!/usr/bin/env python3
"""Compares the decoder with LLVM's, on all different instructions of some programs (Linux, with llvm-mc-20 and objdump).

    tools/decodertest.py MCA PROGRAM..       MCA is the built command

Instructions are the same if their names in LLVM and their lengths are. Counted apart: what we do not know at all."""
import collections
import re
import subprocess
import sys

MARK = "0xcc"  # int3, between any two


def run(command, text=""):
    return subprocess.run(command, input=text, capture_output=True, text=True).stdout


def theirs_of(codes):
    """For each instruction the names that LLVM has for its bytes."""
    lines = "".join(" ".join("0x" + x[n:n + 2] for n in range(0, len(x), 2)) + f" {MARK}\n" for x in codes)
    text = run(["llvm-mc-20", "-triple=x86_64", "-mattr=+avx512f,+avx512vl,+avx512bw,+avx512dq", "-disassemble", "-show-inst"], lines)
    groups, now = [], []
    for name in re.findall(r"<MCInst #\d+ (\w+)", text):
        if name == "INT3":
            groups.append(now)
            now = []
        else:
            now.append(name)
    if len(groups) == len(codes):
        return groups
    if len(codes) == 1:
        return [["unclear"]]  # A mark became a part of an instruction.
    half = len(codes) // 2
    return theirs_of(codes[:half]) + theirs_of(codes[half:])


def main():
    mca, programs = sys.argv[1], sys.argv[2:]
    seen = {}
    for program in programs:
        for line in run(["objdump", "-d", "-w", program]).splitlines():
            parts = line.split("\t")
            if len(parts) > 2 and "(bad)" not in parts[2]:
                code = parts[1].replace(" ", "")
                # One of each kind: the bytes without the numbers would be better, but are not known here.
                seen[code] = parts[2]
    codes = [x for x in seen if len(x) <= 30]
    print(len(codes), "different instructions")
    ours = {}
    for line in run([mca, "decode"], "\n".join(codes) + "\n").splitlines():
        code, length, rest = line.split(" ", 2)
        ours[code] = ("unknown", None) if length == "-" else (rest.split(" ")[0], int(length))
    groups = [group for n in range(0, len(codes), 2000) for group in theirs_of(codes[n:n + 2000])]
    wrong, unknown, fine = collections.defaultdict(list), collections.defaultdict(list), 0
    for code, theirs in zip(codes, groups):
        name, length = ours[code]
        theirs = [x for x in theirs if not x.endswith("_PREFIX")]
        if name == "unknown":
            unknown[theirs[0] if theirs else "none"].append(code)
        elif theirs and name == theirs[0] and 2 * length == len(code):
            fine += 1
        else:
            wrong[name, *theirs].append(code)
    print(fine, "the same")
    for title, found in (("other than LLVM", wrong), ("unknown to us", unknown)):
        print(sum(map(len, found.values())), title)
        for key, some in sorted(found.items(), key=lambda x: -len(x[1]))[:40]:
            print("   ", len(some), key, some[0], seen[some[0]])


main()

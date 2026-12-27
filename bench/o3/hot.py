#!/usr/bin/env python3
"""Where a program spends its cycles, instruction by instruction, whether it has symbols or not.

    hot.py [-n WINDOWS] [-e EVENT] PROGRAM [ARGS..]

Prints the hottest stretches of code, with the share of the cycles in front of each instruction.
"""
import argparse
import collections
import re
import struct
import subprocess
import tempfile

BASE = 0x555555554000  # where Linux puts a program that may lie anywhere if `setarch -R` forbids chance
NEAR = 160


def samples(command, event):
    with tempfile.NamedTemporaryFile() as data:
        subprocess.run(["setarch", "-R", "perf", "record", "-q", "-e", event, "-F", "7000", "-o", data.name, *command],
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        text = subprocess.run(["perf", "script", "-i", data.name, "-F", "ip"], capture_output=True, text=True).stdout
    return collections.Counter(int(x, 16) for x in text.split())


def code_of(program):
    """address -> instruction"""
    text = subprocess.run(["objdump", "-d", "--no-show-raw-insn", program], capture_output=True, text=True).stdout
    if "\t" not in text:  # no sections, as derust writes it
        text = "".join(segment_code(program))
    return {int(m[1], 16): m[2].strip() for m in re.finditer(r"^ *([0-9a-f]+):\t(.*)$", text, re.M)}


def segment_code(program):
    with open(program, "rb") as f:
        head = f.read(64)
        table, count = struct.unpack_from("<Q", head, 32)[0], struct.unpack_from("<H", head, 56)[0]
        for i in range(count):
            f.seek(table + 56 * i)
            kind, flags, offset, address, _, size = struct.unpack("<IIQQQQ", f.read(40))
            if kind == 1 and flags & 1:
                yield subprocess.run(["objdump", "-D", "-b", "binary", "-m", "i386:x86-64", "--no-show-raw-insn", f"--start-address={offset}",
                                      f"--stop-address={offset + size}", f"--adjust-vma={address - offset}" if address != offset else "--adjust-vma=0",
                                      program], capture_output=True, text=True).stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("-n", dest="windows", type=int, default=2)
    parser.add_argument("-e", dest="event", default="cycles:u")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    found = samples(args.command, args.event)
    code = code_of(args.command[0])
    total = sum(found.values())
    here = {ip - BASE if ip >= BASE and ip - BASE in code else ip: n for ip, n in found.items()}
    at = sorted(a for a in here if a in code)
    print(f"{total} samples, {100 * sum(here[a] for a in at) // max(total, 1)} % of them in the program itself")
    groups, last = [], None
    for a in at:
        if last is None or a - last > NEAR:
            groups.append([])
        groups[-1].append(a)
        last = a
    groups.sort(key=lambda g: -sum(here[a] for a in g))
    for g in groups[:args.windows]:
        print(f"--- {100 * sum(here[a] for a in g) / total:.1f} %")
        for a in sorted(x for x in code if g[0] - 16 <= x <= g[-1] + 16):
            share = 100 * here.get(a, 0) / total
            print(f"{share:6.2f}  {a:x}: {code[a]}" if share >= 0.05 else f"        {a:x}: {code[a]}")


if __name__ == "__main__":
    main()

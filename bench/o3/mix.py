#!/usr/bin/env python3
"""What kinds of instructions do the programs of each compiler execute? By sampling where `instructions:u` counts up.

    mix.py [-j JOBS] BINS LABEL..     BINS/PROGRAM/LABEL.0/program, as suite.py makes them; the first label is what the others are compared with

In percent of the instructions of the first label, so rows of different compilers can be subtracted. The mean over programs.
"""
import argparse
import collections
import concurrent.futures
import json
import re
import subprocess
from pathlib import Path

import hot

KINDS = ["load", "stack load", "store", "stack store", "reg move", "constant", "lea", "add/logic", "shift", "mul", "div", "compare", "extend", "cmov/set",
         "branch", "jump", "call/ret", "push/pop", "float", "vector", "nop", "other"]


def kind(text):
    op, _, rest = text.partition(" ")
    rest = rest.split("#")[0].split("<")[0].strip()
    memory = "(" in rest and not op.startswith(("lea", "nop"))
    stack = re.search(r"\((%rsp|%rbp)", rest) and "(%rbp," not in rest
    vector = "xmm" in rest or "ymm" in rest or "zmm" in rest
    if op.startswith(("nop", "data16", "cs", "xchg")) and "%ax,%ax" in rest or op.startswith("nop"):
        return "nop"
    if op.startswith("j"):
        return "jump" if op == "jmp" else "branch"
    if op.startswith(("call", "ret")):
        return "call/ret"
    if op.startswith(("push", "pop")) and not op.startswith("popcnt"):
        return "push/pop"
    if vector and re.search(r"(ss|sd)$", op) and op not in ("movss", "movsd", "vmovss", "vmovsd"):
        return "float"
    to_memory = memory and rest.endswith(")")
    if op.startswith(("mov", "vmov")) and not op.startswith(("movs", "movz")) or op in ("movsd", "movss"):
        if memory:
            return ("stack " if stack else "") + ("store" if to_memory else "load")
        return "vector" if vector and "%r" not in rest and "%e" not in rest else "constant" if rest.startswith("$") else "reg move"
    if vector:
        return "vector"
    if op.startswith(("cmp", "test", "bt")):
        return "compare"
    if op.startswith("lea"):
        return "lea"
    if op.startswith(("movs", "movz", "clt", "cqt", "cwt", "clo", "cqo")):
        return "extend"
    if op.startswith(("cmov", "set")):
        return "cmov/set"
    if op.startswith(("imul", "mul")):
        return "mul"
    if op.startswith(("div", "idiv")):
        return "div"
    if op.startswith(("shl", "shr", "sar", "sal", "rol", "ror")):
        return "shift"
    if op.startswith(("add", "sub", "and", "or", "xor", "inc", "dec", "neg", "not", "adc", "sbb")):
        return "add/logic"
    return "other"


def total(command):
    r = subprocess.run(["perf", "stat", "-x,", "-e", "instructions:u", *command], capture_output=True)
    return int(re.search(rb"^(\d+),,instructions", r.stderr, re.M)[1])


def one(job):
    name, label, command = job
    found = hot.samples(command, "instructions:u")
    code = hot.code_of(command[0])
    mix = collections.Counter()
    for ip, n in found.items():
        mix[kind(code[ip - hot.BASE]) if ip - hot.BASE in code else "outside"] += n
    count = sum(mix.values())
    return name, label, total(command), {k: n / count for k, n in mix.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("-j", dest="jobs", type=int, default=6)
    parser.add_argument("-o", dest="output")
    parser.add_argument("bins", type=Path)
    parser.add_argument("labels", nargs="+")
    args = parser.parse_args()
    arguments = json.loads((args.bins / "arguments.json").read_text())
    jobs = [(name, label, [str(args.bins / name / f"{label}.0/program"), *arguments[name]]) for name in arguments for label in args.labels]
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        results = list(pool.map(one, jobs))
    totals = {(name, label): count for name, label, count, _ in results}
    mean = {label: collections.Counter() for label in args.labels}
    for name, label, count, mix in results:
        for k, share in mix.items():
            mean[label][k] += 100 * share * count / totals[name, args.labels[0]] / len(arguments)
    print(f"{'':12}" + "".join(f"{label:>10}" for label in args.labels))
    for k in [*KINDS, "outside"]:
        print(f"{k:12}" + "".join(f"{mean[label][k]:10.1f}" for label in args.labels))
    print(f"{'all':12}" + "".join(f"{sum(mean[label].values()):10.1f}" for label in args.labels))
    if args.output:
        Path(args.output).write_text(json.dumps(results))


if __name__ == "__main__":
    main()

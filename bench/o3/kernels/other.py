#!/usr/bin/env python3
"""What do other compilers make of kernels.c? Their assembly comes from Compiler Explorer (godbolt.org), so none need be installed.
That is somebody else's machine: fetch once, and use compilers of our own (/scratch/o3/compilers on simbox) for anything repeated.

    other.py fetch DIR    writes DIR/NAME.s for each compiler below; sends kernels.c to godbolt.org
    other.py time DIR     Linux x86-64: assembles, links with drive.c, runs; cycles of each kernel, times the best (call it with `quiet`)
"""
import json
import math
import os
import re
import subprocess
import sys
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
COMPILERS = {
    "gcc16": ("cg162", "-O3"), "clang23": ("cclang2318", "-O3"), "icc": ("cicc2021100", "-O3"), "icx": ("cicxlatest", "-O3 -fp-model=precise"), "aocc": ("caocc600", "-O3"),
    "nvc": ("nvc_x86_26_9", "-O3 -Kieee"),
}
LIBRARIES = os.environ.get("LIBRARIES", "").split()  # such as Intel's libsvml.a
V3 = " -march=x86-64-v3"


def fetch(folder):
    folder.mkdir(parents=True, exist_ok=True)
    source = (HERE / "kernels.c").read_text()
    for name, (compiler, options) in COMPILERS.items():
        for suffix, more in [("", ""), ("-v3", " -march=core-avx2" if name == "icc" else V3)]:
            wanted = {"source": source, "options": {"userArguments": options + more + " -fno-builtin -fno-pic", "filters": {
                "binary": False, "commentOnly": False, "directives": False, "labels": False, "trim": False, "intel": False, "libraryCode": False}}}
            request = urllib.request.Request(f"https://godbolt.org/api/compiler/{compiler}/compile", json.dumps(wanted).encode(),
                                             {"Content-Type": "application/json", "Accept": "application/json", "User-Agent": "kernels"})
            with urllib.request.urlopen(request, timeout=90) as answer:
                got = json.load(answer)
            if got["code"]:
                print(name + suffix, "failed:", " ".join(x["text"] for x in got["stderr"])[:300])
                continue
            (folder / f"{name}{suffix}.s").write_text("\n".join(x["text"] for x in got["asm"]) + "\n")
            print(name + suffix, len(got["asm"]), "lines")


def time(folder):
    cycles = {}
    for path in sorted(folder.glob("*.s")):
        program = path.with_suffix("")
        # New directives of LLVM that GNU's assembler does not know: alignment of fns, a list of addresses, checksums of files.
        text = path.read_text()
        if re.search(r"\.(prefalign|addrsig)", text):
            text = re.sub(r"^\s*\.prefalign.*", "\t.p2align 4", text, flags=re.M)
            text = re.sub(r"^\s*\.(addrsig|file|loc)\s.*\n", "", text, flags=re.M)
            text = re.sub(r"^\s*\.addrsig\n", "", text, flags=re.M)
        plain = path.with_suffix(".plain")
        plain.write_text(text)
        done = subprocess.run(["gcc", "-O1", "-no-pie", "-w", str(HERE / "drive.c"), "-x", "assembler", str(plain), "-x", "none", *LIBRARIES, "-o", str(program)],
                              capture_output=True, text=True, errors="replace")
        if done.returncode:
            print(path.stem, done.stderr[:300])
            continue
        runs = [subprocess.run(["taskset", "-c", "2", str(program)], capture_output=True, text=True).stdout.split("\n") for _ in range(5)]
        for lines in zip(*runs):
            if lines[0]:
                cycles.setdefault(lines[0].split()[0], {})[path.stem] = min(int(line.split()[1]) for line in lines), lines[0].split()[2]
    names = sorted({n for row in cycles.values() for n in row}, key=lambda n: (n.endswith("-v3"), n))
    print(f"{'':8}{'cycles':>9}" + "".join(f"{n:>12}" for n in names))
    logs = {n: [] for n in names}
    for kernel, row in cycles.items():
        best = min(row[n][0] for n in row)
        if len({r[1] for r in row.values()}) > 1:
            print("results differ:", kernel, {n: r[1] for n, r in row.items()})
        print(f"{kernel:8}{best:9}" + "".join(f"{row[n][0] / best:12.2f}" for n in names))
        for n in names:
            logs[n].append(math.log(row[n][0] / best))
    print(f"{'mean':17}" + "".join(f"{math.exp(sum(logs[n]) / len(logs[n])):12.2f}" for n in names))


if __name__ == "__main__":
    {"fetch": fetch, "time": time}[sys.argv[1]](Path(sys.argv[2]).resolve())

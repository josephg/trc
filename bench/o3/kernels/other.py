#!/usr/bin/env python3
"""Do other compilers make faster code than GCC and clang? Their assembly of kernels.c comes from Compiler Explorer (godbolt.org).

    other.py fetch DIR             DIR/NAME.s for each compiler below. That is somebody else's machine: one request after the other, with a pause,
                                   and only for what DIR does not have of this very kernels.c yet
    other.py time DIR [SEEDS]      Linux x86-64: each compiler's code in SEEDS (8) layouts, once each; writes DIR/times.json. Call it with `quiet`
    other.py report DIR [BASE]     cycles, times those of BASE (clang), with 95 % intervals; `-` where no code is there or its result is wrong

Nothing of icc, icx, AOCC or nvc is installed here, nor any of their libraries: what they call of those is in drive.c or missing.
Floats may not be computed in another order, as in Rust: results are compared to the last bit.
"""
import hashlib
import json
import math
import random
import re
import subprocess
import sys
import time as clock
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent.parent.parent / "tools"))
import stats  # noqa: E402

COMPILERS = {
    "clang": ("cclang2318", "-O3 -ffp-contract=off"),
    "gcc": ("cg162", "-O3 -ffp-contract=off"),
    "icx": ("cicxlatest", "-O3 -fp-model=precise -ffp-contract=off"),
    "icc": ("cicc2021100", "-O3 -fp-model precise -no-fma"),
    "aocc": ("caocc600", "-O3 -ffp-contract=off"),
    "nvc": ("nvc_x86_26_9", "-O3 -Kieee -Mnofma"),
}
LEVELS = {"": "", "-v3": " -march=x86-64-v3"}
PAUSE = 3


def options(name, level):
    _, flags = COMPILERS[name]
    march = LEVELS[level]
    if march and name == "icc":
        march = " -march=core-avx2"
    if march and name == "nvc":
        march = " -tp=x86-64-v3"
    if not march and name == "nvc":
        march = " -tp=px"  # any x86-64; without it nvc takes the machine that it runs on
    return flags + march + ("" if name == "nvc" else " -fno-pic -g0")


def fetch(folder):
    folder.mkdir(parents=True, exist_ok=True)
    source = (HERE / "kernels.c").read_text()
    for name, (compiler, _) in COMPILERS.items():
        for level in LEVELS:
            arguments = options(name, level)
            mark = "# " + hashlib.sha256((source + compiler + arguments).encode()).hexdigest()
            path = folder / f"{name}{level}.s"
            if path.exists() and path.read_text().startswith(mark):
                continue
            wanted = {"source": source, "options": {"userArguments": arguments, "filters": dict.fromkeys(
                ["binary", "commentOnly", "directives", "labels", "trim", "intel", "libraryCode"], False)}}
            request = urllib.request.Request(f"https://godbolt.org/api/compiler/{compiler}/compile", json.dumps(wanted).encode(),
                                             {"Content-Type": "application/json", "Accept": "application/json", "User-Agent": "kernels"})
            with urllib.request.urlopen(request, timeout=90) as answer:
                got = json.load(answer)
            clock.sleep(PAUSE)
            if got["code"]:
                print(name + level, "failed:", " ".join(x["text"] for x in got["stderr"])[:300])
                continue
            path.write_text(mark + "\n" + "\n".join(x["text"] for x in got["asm"]) + "\n")
            print(name + level, len(got["asm"]), "lines")


def moved(text, seed):
    """The same code with every fn elsewhere, still at a multiple of 16; without directives that GNU's assembler does not know."""
    text = re.sub(r"^\s*\.prefalign.*", "\t.p2align 4", text, flags=re.M)
    text = re.sub(r"^\s*\.addrsig.*\n", "", text, flags=re.M)
    if ".p2align 4" in text and "clang" in text:
        text = re.sub(r"^\s*\.file\s.*\n", "", text, flags=re.M)
    chance = random.Random(seed)
    return re.sub(r"^(k_\w+:)", lambda m: f"\t.skip {16 * chance.randrange(64)}, 0x90\n{m[1]}", text, flags=re.M)


def time(folder, seeds="8"):
    build = folder / "build"
    build.mkdir(exist_ok=True)
    programs = []
    for path in sorted(folder.glob("*.s")):
        for seed in range(int(seeds)):
            source, program = build / f"{path.stem}.{seed}.s", build / f"{path.stem}.{seed}"
            source.write_text(moved(path.read_text(), seed))
            done = subprocess.run(["gcc", "-O1", "-no-pie", "-w", str(HERE / "drive.c"), str(source), "-lm", "-o", str(program)], capture_output=True, text=True, errors="replace")
            if done.returncode:
                missing = sorted(set(re.findall(r"undefined reference to `(\w+)'", done.stderr)))
                print(path.stem, "does not link:", missing or done.stderr[:300])
                break
            programs.append((path.stem, program))
    random.shuffle(programs)
    runs = {}
    for name, program in programs:
        out = subprocess.run(["taskset", "-c", "2", str(program)], capture_output=True, text=True, timeout=60).stdout
        for line in out.splitlines():
            kernel, cycles, result = line.split()
            runs.setdefault(kernel, {}).setdefault(name, []).append((int(cycles), result))
    (folder / "times.json").write_text(json.dumps(runs))


def report(folder, base="clang"):
    runs = json.loads((folder / "times.json").read_text())
    for level in LEVELS:
        two = {}
        names = [n + level for n in COMPILERS]
        ratios, wins = {n: [] for n in names}, dict.fromkeys(names, 0)
        print(f"\n{'x86-64' + level:10}{'cycles':>9}" + "".join(f"{n:>18}" for n in names))
        for kernel, by_name in runs.items():
            right = by_name[base + level][0][1]
            reference = [[c] for c, _ in by_name[base + level]]
            cells = []
            times = {}
            for n in names:
                if n not in by_name or by_name[n][0][1] != right:
                    cells.append(f"{'wrong result' if n in by_name else '-':>18}")
                    continue
                ratio = stats.compare([[c] for c, _ in by_name[n]], reference)
                times[n] = ratio.ratio
                ratios[n].append((kernel, ratio))
                low, high = ratio.interval()
                cells.append(f"{ratio.ratio:.2f} {low:.2f}-{high:.2f}".rjust(18))
            two[kernel] = open_two = min(times.get(f"clang{level}", 9e9), times.get(f"gcc{level}", 9e9))
            for n in names:
                wins[n] += n in times and times[n] < 0.95 * open_two
            print(f"{kernel:10}{stats.value(reference):9.0f}" + "".join(cells))
        print(f"{'mean':19}" + "".join(str_mean(ratios[n]) for n in names))
        for what, skip in [("to better of 2", ()), ("  without fib", ("fib",))]:
            logs = {n: [r.log - math.log(two[k]) for k, r in ratios[n] if k not in skip] for n in names}
            print(f"{what:19}" + "".join(f"{math.exp(sum(x) / len(x)):18.2f}" if x else f"{'-':>18}" for x in logs.values()))
        print(f"{'without fib':19}" + "".join(str_mean([r for r in ratios[n] if r[0] != "fib"]) for n in names))
        print(f"{'5 % before both':19}" + "".join(f"{wins[n]:18}" for n in names))
        print(f"{'median':19}" + "".join(f"{sorted(r.ratio for _, r in ratios[n])[len(ratios[n]) // 2]:18.2f}" for n in names if ratios[n]))


def str_mean(ratios):
    if not ratios:
        return f"{'-':>18}"
    mean = stats.mean_ratio([r for _, r in ratios])
    low, high = mean.interval()
    return f"{mean.ratio:.2f} {low:.2f}-{high:.2f}".rjust(18)


if __name__ == "__main__":
    {"fetch": fetch, "time": time, "report": report}[sys.argv[1]](Path(sys.argv[2]).resolve(), *sys.argv[3:])

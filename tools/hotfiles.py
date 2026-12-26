#!/usr/bin/env python3
"""In which source files, and in which lines, does derust spend its instructions? For Linux, with a compiler that has line tables (tools/pgo.sh makes such).

    tools/hotfiles.py COMPILER FILE.rs.. [-- ARGS..]     ARGS go to the compiler, for instance -O
        --lines A.rs,B.rs    also the lines of these files of the compiler
        --runs N             so many compilations of each program (40)

An instruction counts for the innermost place in core/src that it was inlined from, so what std does counts for its caller.

A trap: with a sample every 20,000 instructions the kernel throttles perf, loses two thirds of the samples without a word, and the
shares are wrong, because it loses them where many come at once. So one sample each 1,000,003 instructions, over many runs, and the
sum is compared with what `perf stat` counts. The first run makes the image of the library and is left out.
"""
import argparse
import collections
import re
import subprocess
import sys
import tempfile

PERIOD = 1_000_003
EVENT = "instructions:u"


def output_of(command, **more):
    return subprocess.run(command, capture_output=True, text=True, errors="replace", timeout=600, **more).stdout


def symbols_of(compiler):
    rows = (line.split() for line in output_of(["nm", compiler]).splitlines())
    return {row[2]: int(row[0], 16) for row in rows if len(row) == 3}


def sample(command, data, symbols):
    """Addresses in the compiler of the samples of one run."""
    subprocess.run(["perf", "record", "-q", "-e", EVENT, "-c", str(PERIOD), "-o", data, *command], capture_output=True, timeout=600)
    for line in output_of(["perf", "script", "-i", data, "-F", "ip,sym,symoff"]).splitlines():
        words = line.split()
        name, _, offset = words[1].partition("+0x") if len(words) == 2 else ("", "", "")
        yield symbols[name] + int(offset, 16) if name in symbols and offset else None


def instructions(command):
    """What `perf stat` counts for one run, in millions."""
    done = subprocess.run(["perf", "stat", "-x", ",", "-e", EVENT, *command], capture_output=True, text=True, timeout=600)
    return next(int(line.split(",")[0]) for line in done.stderr.splitlines() if EVENT in line) / 1e6


def places(compiler, addresses):
    """{address: FILE.rs:LINE of the compiler}"""
    text = output_of(["addr2line", "-a", "-i", "-e", compiler], input="".join(f"{address:x}\n" for address in addresses))
    found, address = {}, None
    for line in text.splitlines():
        if line.startswith("0x"):
            address = int(line, 16)
        elif "/core/src/" in line and "library/" not in line and "/rustlib/" not in line:
            place = line.split("/core/src/")[-1]
            found.setdefault(address, re.sub(r" \(.*", "", place))
    return found


def percentages(counts, total, most):
    return "  ".join(f"{name} {100 * count / total:.1f}" for name, count in counts.most_common(most))


def profile(args, program, symbols):
    with tempfile.TemporaryDirectory() as folder:
        command = [args.compiler, program, "-o", f"{folder}/out", "-j", "1", *args.arguments]
        subprocess.run(command, capture_output=True, timeout=600)
        counted = instructions(command)
        samples = collections.Counter()
        for _ in range(args.runs):
            samples.update(sample(command, f"{folder}/data", symbols))
    total = sum(samples.values())
    found = places(args.compiler, [address for address in samples if address is not None])
    files, lines = collections.Counter(), collections.Counter()
    for address, count in samples.items():
        place = found.get(address, "elsewhere")
        files[place.split(":")[0]] += count
        if place.split(":")[0] in args.lines.split(","):
            lines[place] += count
    sampled = total / args.runs * PERIOD / 1e6
    print(f"{program}: {counted:.0f} M instructions, {sampled:.0f} M sampled")
    if abs(sampled / counted - 1) > 0.1:
        print("!!! these should be the same: samples were lost, so do not trust the shares")
    print(percentages(files, total, 45))
    print(percentages(lines, total, 200))


def main():
    own, given = sys.argv[1:], []
    if "--" in own:
        given = own[own.index("--") + 1 :]
        own = own[: own.index("--")]
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("compiler")
    parser.add_argument("programs", nargs="+")
    parser.add_argument("--lines", default="")
    parser.add_argument("--runs", type=int, default=40)
    args = parser.parse_args(own)
    args.arguments = given
    symbols = symbols_of(args.compiler)
    for program in args.programs:
        profile(args, program, symbols)


if __name__ == "__main__":
    main()

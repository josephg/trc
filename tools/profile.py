#!/usr/bin/env python3
"""Where a program made by derust spends its time, by fn. Our programs have no table of symbols, so perf cannot say it.

    tools/profile.py MAP PROGRAM [ARGUMENT..]       on Linux; MAP is what `MAP=1 derust .. -o PROGRAM` wrote to stderr
    tools/profile.py --code N ..                    the machine code around the N hottest places too

Counts instructions, which do not depend on where the code lies; `--cycles` counts cycles."""
import argparse
import bisect
import collections
import re
import subprocess
import tempfile
from pathlib import Path


def read_map(path):
    """The fns as a sorted list of (place in the file, name)."""
    lines = (line.split(" ", 2) for line in Path(path).read_text().splitlines() if line.startswith("MAP "))
    return sorted((int(place, 16), name) for _, place, name in lines)


def code_segment(program):
    """Place in the file, address and size of the code."""
    for line in subprocess.run(["readelf", "-lW", program], capture_output=True, text=True).stdout.splitlines():
        words = line.split()
        if words[:1] == ["LOAD"] and "E" in words[6:8]:
            return int(words[1], 16), int(words[2], 16), int(words[4], 16)
    raise SystemExit(f"{program}: no code found")


def samples(program, arguments, event, period, data):
    """Of each sample in the program itself: its place in the file. And the number of all samples."""
    subprocess.run(["perf", "record", "-q", "-B", "-N", "-e", event, "-c", str(period), "-o", data, program, *arguments],
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    text = subprocess.run(["perf", "script", "-i", data, "--show-mmap-events", "--no-inline", "-F", "comm,ip,dso,event"],
                          capture_output=True, text=True).stdout
    name, maps, places, total = Path(program).resolve().name, [], [], 0
    for line in text.splitlines():
        found = re.search(r"MMAP2? .*\[(0x\w+)\((0x\w+)\) @ (0x\w+|0) .*r-xp (\S+)", line)
        if found:
            if Path(found[4]).name == name:
                start, size, at = (int(x, 16) for x in found.groups()[:3])
                maps.append((start, size, at))
            continue
        found = re.search(r"\b([0-9a-f]{4,16}) \(", line)
        if found:
            total += 1
            ip = int(found[1], 16)
            places += [ip - start + at for start, size, at in maps if start <= ip < start + size]
    return places, total


def show_fns(fns, places, total):
    starts = [place for place, _ in fns]
    count = collections.Counter()
    for place in places:
        i = bisect.bisect_right(starts, place) - 1
        count[fns[i][1] if i >= 0 else "?"] += 1
    print(f"{total} samples, {100 * len(places) / max(total, 1):.0f} % in the program itself")
    for name, n in count.most_common(25):
        print(f"{100 * n / total:6.2f} %  {name[:170]}")


def show_code(program, places, total, number):
    at, address, size = code_segment(program)
    with tempfile.NamedTemporaryFile() as raw:
        raw.write(Path(program).read_bytes()[at:at + size])
        raw.flush()
        text = subprocess.run(["objdump", "-D", "-b", "binary", "-m", "i386:x86-64", f"--adjust-vma={at}", "--no-show-raw-insn", raw.name],
                              capture_output=True, text=True).stdout
    code = [(int(found[1], 16), found[2]) for line in text.splitlines() if (found := re.match(r"\s*([0-9a-f]+):\s*(.*)", line))]
    count, row = collections.Counter(places), {place: i for i, (place, _) in enumerate(code)}
    shown = {i for place, _ in count.most_common(number) if place in row for i in range(max(row[place] - 6, 0), min(row[place] + 7, len(code)))}
    last = -1
    for i in sorted(shown):
        if i != last + 1:
            print("--")
        last = i
        print(f"{100 * count[code[i][0]] / total:6.2f}  {code[i][0]:x}  {code[i][1]}")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--code", type=int, default=0, metavar="N")
    p.add_argument("--cycles", action="store_true")
    p.add_argument("--period", type=int, default=200003)
    p.add_argument("map")
    p.add_argument("program")
    p.add_argument("arguments", nargs=argparse.REMAINDER)
    o = p.parse_args()
    with tempfile.TemporaryDirectory() as d:
        places, total = samples(str(Path(o.program).resolve()), o.arguments, "cycles:u" if o.cycles else "instructions:u", o.period, f"{d}/data")
    if not total:
        raise SystemExit("no samples: does the program run, and may perf be used?")
    show_fns(read_map(o.map), places, total)
    if o.code:
        show_code(o.program, places, total, o.code)


if __name__ == "__main__":
    main()

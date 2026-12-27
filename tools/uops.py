#!/usr/bin/env python3
"""What instructions of x86-64 cost, as uops.info has measured it: micro-operations, cycles between two that do not depend on each other, and latency.

    tools/uops.py PATTERN..           e.g. '^VZEROUPPER' 'VPSRLW \\(YMM'; patterns are for names as `VPSRLW (YMM, YMM, I8)`
    tools/uops.py -a ZEN4,SKL,ADL-P PATTERN..

Reads target/cpu-docs/uops/instructions.xml of the main checkout (143 MB, from https://uops.info/instructions.xml; fetch it once, not for each use).
Latency is the longest of any operand to any result. Rules on whole sequences are in docs/research/cpu-costs.md."""
import argparse
import os
import re
import subprocess
import xml.etree.ElementTree as ElementTree


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("-a", default="HSW,SKL,ICL,ADL-P,ZEN2,ZEN3,ZEN4,ZEN5")
    parser.add_argument("patterns", nargs="+")
    args = parser.parse_args()
    machines = args.a.split(",")
    here = os.path.dirname(os.path.abspath(__file__))
    git = subprocess.run(["git", "rev-parse", "--path-format=absolute", "--git-common-dir"], cwd=here, capture_output=True, text=True, check=True).stdout.strip()
    table = f"{os.path.dirname(git)}/target/cpu-docs/uops/instructions.xml"
    if not os.path.exists(table):
        raise SystemExit(f"{table} is not there: see --help")
    wanted = re.compile("|".join(args.patterns), re.I)
    print(f"{'uops, cycles each, latency':44}" + "".join(f"{m:15}" for m in machines))
    for _, element in ElementTree.iterparse(table):
        if element.tag != "instruction":
            continue
        if wanted.search(element.get("string", "")):
            cells = {}
            for machine in element.findall("architecture"):
                measured = machine.find("measurement")
                if measured is not None:
                    cycles = [int(x) for l in measured.findall("latency") for x in (l.get("cycles"), l.get("max_cycles")) if x]
                    each = measured.get("TP_loop") or measured.get("TP_unrolled") or "?"
                    cells[machine.get("name")] = f"{measured.get('uops')}, {each}, {max(cycles, default='-')}"
            print(f"{element.get('string')[:43]:44}" + "".join(f"{cells.get(m, ''):15}" for m in machines))
        element.clear()


if __name__ == "__main__":
    main()

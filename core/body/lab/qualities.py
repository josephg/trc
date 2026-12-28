#!/usr/bin/env python3
"""On leaf, after dump.sh std and dump.sh crates: qualities.py > qualities.txt: what rustc says of constants and functions for values that live
for ever, by path, for the lab's data, which lack these rows."""
import glob

found = {"# Written by qualities.py. `qualities`: has the value a cell in it, something to drop?"}
for path in sorted(glob.glob("/scratch/derust/core-body/std/out/*") + glob.glob("/scratch/derust/core-body/crates/out/*")):
    if not path.endswith((".world", ".bodies")):
        continue
    names, rows = {}, []
    with open(path, errors="replace") as f:
        for line in f:
            what, _, rest = line.rstrip("\n").partition(" ")
            if what == "D":
                number, _, name = rest.split(" ", 2)
                names[number] = name
            elif what in ("promotable", "qualities"):
                rows.append((what, *rest.split(" ")))
    found |= {" ".join([what, names[number], *more]) for what, number, *more in rows}
print("\n".join(sorted(found)))

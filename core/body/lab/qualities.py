#!/usr/bin/env python3
"""q test --data bodies -- core/body/lab/qualities.py : prints qualities.txt: what rustc says of constants and functions for values that live
for ever, by path, for the lab's data, which lack these rows."""
import glob
import os

found = {"# Written by qualities.py. `qualities`: has the value a cell in it, something to drop?"}
for path in sorted(glob.glob(f"{os.environ['DATA']}/bodies/std/out/*") + glob.glob(f"{os.environ['DATA']}/bodies/crates/out/*")):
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

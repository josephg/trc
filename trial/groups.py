#!/usr/bin/env python3
"""Whether a crate comes out the same whatever the size of the groups is: groups.py CRATE.. on leaf, with $DERUST. What must be equal: which bodies are
refused and why, and that it compiles, with groups of 1, 2, 7, 16, 64 and 100000."""
import os, re, sys, tempfile, subprocess
H = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, H); import real
t = tempfile.mkdtemp(prefix="groups"); bad = 0
for n in sys.argv[1:]:
    c = real.Crate(t, n); why = c.expand()
    if why: print(n, why); bad = 1; continue
    c.compile("old"); first = None
    for g in 1, 2, 7, 16, 64, 100000:
        r = c.compile("core", core={"CORE_GROUP": str(g)}); took, _, each = real.bodies(r[2]); each = {k: sorted(v) for k, v in each.items()}
        if first is None: first = (r[0], took, each)
        elif (r[0], took, each) != first: bad = 1; print(f"{n} in groups of {g}: ends with {r[0]}, {took} bodies for {first[1]}; more: {[(k, v) for k, v in each.items() if first[2].get(k) != v][:5]}\n" + "\n".join(l for l in r[2].splitlines() if not l.startswith("SLICE"))[:1500])
    print(n, first[1], "bodies", flush=True)
subprocess.run(["rm", "-rf", t]); sys.exit(bad)

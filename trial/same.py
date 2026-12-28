#!/usr/bin/env python3
"""Whether two compilers of this branch make the same library of each crate with the new core, byte for byte, and refuse the same bodies.
On leaf, with $OLD and $NEW: same.py CRATE..     It fails if a crate differs or if none of its bodies went the new way."""
import hashlib, os, sys, tempfile, subprocess
H = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [H, H + "/../tools"]; os.environ["DERUST"] = os.environ["NEW"]; import real, samebytes
t = tempfile.mkdtemp(prefix="same"); bad = []
def made(k, d, n):
    """By one compiler with its own dependencies: how it ended, a hash of the library without the number of the build, how many bodies, and why others were refused."""
    real.D = d; x = f"{t}/x"; subprocess.run(["rm", "-rf", x]); os.makedirs(x)  # a library holds the path of its source
    c = real.Crate(x, n); why = c.expand()
    if why: return why, "", 0, []
    c.compile("old")  # for those that need it
    out = f"{x}/new.rlib"; r = real.run([d, *c.words, *c.externs("old"), "--crate-type=lib", "--reproducible", "-j", "1", "-o", out, c.text], {**c.env, "DERUST_CORE": "1", "SLICE": "1", "CORE_GROUP": "1"}, 300)
    took, reasons, _ = real.bodies(r[2])
    if r[0]: return " ".join(l for l in r[2].splitlines() if not l.startswith("SLICE"))[:500], "", took, sorted(reasons.items())
    return "", samebytes.lasting(open(out, "rb").read()), took, sorted(reasons.items())
for n in sys.argv[1:]:
    a, b = (made(k, os.environ[k], n) for k in ("OLD", "NEW")); same = a == b and a[2] > 0 and not a[0]; bad += [] if same else [n]
    print(f"{n}: {'the same' if same else 'DIFFERENT'}, {a[2]} and {b[2]} bodies new" + ("" if same else f"\n   {a[0] or a[1][:12]}\n   {b[0] or b[1][:12]}\n   only old {[x for x in a[3] if x not in b[3]][:8]}; only new {[x for x in b[3] if x not in a[3]][:8]}"), flush=True)
subprocess.run(["rm", "-rf", t]); print("differ:", *bad); sys.exit(bool(bad))

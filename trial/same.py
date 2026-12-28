#!/usr/bin/env python3
"""Whether two compilers of this branch make the same library of each crate with the new core, byte for byte, and refuse the same bodies.
On leaf, with $OLD and $NEW: same.py CRATE..     It fails if a crate differs or if none of its bodies went the new way."""
import hashlib, os, sys, tempfile, subprocess
H = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, H); os.environ["DERUST"] = os.environ["NEW"]; import real
t = tempfile.mkdtemp(prefix="same"); bad = []
for n in sys.argv[1:]:
    c = real.Crate(t, n); why = c.expand()
    if why: bad.append(n); print(n, why); continue
    c.compile("old"); got = []
    for d in os.environ["OLD"], os.environ["NEW"]:
        out = f"{t}/new.rlib"
        r = real.run([d, *c.words, *c.externs("old"), "--crate-type=lib", "--reproducible", "-j", "1", "-o", out, c.text], {**c.env, "DERUST_CORE": "1", "SLICE": "1"}, 300)
        took, reasons, _ = real.bodies(r[2]); got.append((r[0], hashlib.sha256(open(out, "rb").read()).hexdigest()[:16] if not r[0] else "", took, sorted(reasons.items())))
        if r[0]: print(f"{n}: {d} ends with {r[0]}: " + " ".join(l for l in r[2].splitlines() if not l.startswith("SLICE"))[:500])
        else: os.remove(out)
    same = got[0] == got[1] and got[0][2] > 0 and not got[0][0]; bad += [] if same else [n]
    print(f"{n}: {'the same' if same else 'DIFFERENT'}, {got[0][2]} and {got[1][2]} bodies new" + ("" if same else f"\n   {got[0][0]} {got[0][1]} {got[1][0]} {got[1][1]}; only old {[x for x in got[0][3] if x not in got[1][3]][:8]}; only new {[x for x in got[1][3] if x not in got[0][3]][:8]}"), flush=True)
subprocess.run(["rm", "-rf", t]); print("differ:", *bad); sys.exit(bool(bad))

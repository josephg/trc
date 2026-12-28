#!/usr/bin/env python3
"""Whether two compilers of this branch make the same library of each crate with the new core: equally long, from the same bodies, the same ones refused,
and all words equal but for less than one in a thousand. More can't be asked, as each compiler makes the library of Rust for itself and numbers its types
a little differently each time: what holds such a number differs. So this finds other instructions, but not every other number.
On leaf, with $OLD and $NEW: same.py CRATE..     It fails if a crate differs or if none of its bodies went the new way."""
import collections, os, struct, sys, tempfile, subprocess
H = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [H, H + "/../tools"]; os.environ["DERUST"] = os.environ["NEW"]; import real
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
    return "", open(out, "rb").read(), took, sorted(reasons.items())
def places(a, b):
    """How many words differ in any other way than by one of the three commonest differences: where one compiler's own library has ten rows less, all
    numbers of rows behind them are less by ten."""
    if len(a) != len(b): return max(len(a), len(b))
    n = len(a) // 4; x, y = struct.unpack(f"<{n}I", a[: 4 * n]), struct.unpack(f"<{n}I", b[: 4 * n]); by = collections.Counter(q - p for p, q in zip(x, y) if p != q)
    return sum(by.values()) - sum(k for _, k in by.most_common(3))
for n in sys.argv[1:]:
    a, b = (made(k, os.environ[k], n) for k in ("OLD", "NEW")); many = places(a[1], b[1]) if a[1] and b[1] else 0; same = not a[0] and not b[0] and a[2:] == b[2:] and a[2] > 0 and many * 4000 <= len(a[1]) + 400000; bad += [] if same else [n]
    print(f"{n}: {'the same' if same else 'DIFFERENT'}, {a[2]} and {b[2]} bodies new, {len(a[1])} and {len(b[1])} bytes, {many} places differ" + ("" if same else f"\n   {a[0]}\n   {b[0]}\n   only old {[x for x in a[3] if x not in b[3]][:8]}; only new {[x for x in b[3] if x not in a[3]][:8]}"), flush=True)
subprocess.run(["rm", "-rf", t]); print("differ:", *bad); sys.exit(bool(bad))

#!/usr/bin/env python3
"""Where the libraries of two compilers differ: bytes.py CRATE on leaf, with $OLD and $NEW."""
import os, sys, tempfile, subprocess, collections
H = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, H); os.environ["DERUST"] = os.environ["NEW"]; import real
t = tempfile.mkdtemp(prefix="bytes"); made = []
for d in os.environ["OLD"], os.environ["OLD"], os.environ["NEW"]:
    x = f"{t}/x"; subprocess.run(["rm", "-rf", x]); os.makedirs(x); real.D = d; c = real.Crate(x, sys.argv[1]); print(c.expand() or "", end=""); c.compile("old"); out = f"{x}/new.rlib"
    r = real.run([d, *c.words, *c.externs("old"), "--crate-type=lib", "--reproducible", "-j", "1", "-o", out, c.text], {**c.env, "DERUST_CORE": "1", "CORE_GROUP": "1"}, 300); print(r[0], r[2][-300:]); made.append(open(out, "rb").read())
for name, a, b in ("OLD twice", made[0], made[1]), ("OLD and NEW", made[1], made[2]):
    at = [i for i in range(min(len(a), len(b))) if a[i] != b[i]]; print(name, len(a), len(b), "bytes;", len(at), "differ")
    runs = []
    for i in at:
        if runs and i - runs[-1][1] < 16: runs[-1][1] = i
        else: runs.append([i, i])
    for i, j in runs[:12]: print(f"  {i:8} {a[max(0, i - 8):j + 9].hex()}\n           {b[max(0, i - 8):j + 9].hex()}"[:400])
    print("  places by 64 KB:", dict(collections.Counter(i >> 16 for i, _ in runs).most_common(12)))
subprocess.run(["rm", "-rf", t])

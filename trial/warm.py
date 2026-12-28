#!/usr/bin/env python3
"""Does a body cost less the longer the process runs? On simbox, with $DERUST: warm.py CRATE..   For each tenth of the bodies in the order of the
work: ns a token (with 30 tokens more for each body), the median of 7 runs."""
import os, re, statistics, subprocess, sys, tempfile
H = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [H, H + "/../tools"]; import real
t = tempfile.mkdtemp(prefix="warm"); rows = []
for n in sys.argv[1:]:
    c = real.Crate(t, n); bad = c.expand()
    if bad: print(n, bad); continue
    open(f"{t}/refused", "w").close(); c.compile("old"); c.compile("core", core={"CORE_REFUSED": f"{t}/refused"}); c.compile("old"); runs = []
    for _ in range(7):
        w = [real.D, *c.words, *c.externs("old"), "--crate-type=lib", "-C", "borrowck=no", "-o", f"{t}/none.rlib", c.text, "-j", "1"]
        s = subprocess.run(w, env={**os.environ, **c.env, "DERUST_CORE": "1", "CORE_EACH": "1", "CORE_GROUP": "64", "CORE_SKIP": f"{t}/refused"}, capture_output=True, text=True).stderr
        if "COREEACH" not in s: sys.exit(s[-1500:])
        l = [tuple(map(int, x.split(":"))) for x in re.search(r"^COREEACH (.*)", s, re.M)[1].split()]; runs.append([sum(x[1] for x in l[len(l) * k // 10 : len(l) * (k + 1) // 10]) / sum(x[0] + 30 for x in l[len(l) * k // 10 : len(l) * (k + 1) // 10]) for k in range(10)])
    m = [statistics.median(r[k] for r in runs) for k in range(10)]; rows.append(m); print(f"{n:16} {len(l):5} bodies " + " ".join(f"{x:6.0f}" for x in m), flush=True)
print(f"{'mean':16}              " + " ".join(f"{statistics.mean(r[k] for r in rows):6.0f}" for k in range(10))); subprocess.run(["rm", "-rf", t])

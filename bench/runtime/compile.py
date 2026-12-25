#!/usr/bin/env python3
"""compile.py [-n ROUNDS] [-c CPU] [-o OUT.json] DERUST[=LABEL].. : time to compile the programs of this directory, linking included, with
these compilers and with rustc at each level, and the size of the code of the program itself (of rustc: the symbols of its own crate).
Variants are interleaved; prints medians summed over all programs, and how many rounds."""
import sys, os, glob, time, subprocess, statistics as st, json, tempfile, resource
sys.path.append(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../tools"))
import rustversion  # rustc of the version that we follow
a = sys.argv[1:]; n = 5; cpu = None; out = None; cs = []
while a:
    x = a.pop(0)
    if x == "-n": n = int(a.pop(0))
    elif x == "-c": cpu = a.pop(0)
    elif x == "-o": out = a.pop(0)
    else: p, _, l = x.partition("="); cs.append((l or os.path.basename(p), [os.path.abspath(p), "-j", "1"]))
R = ["rustc", "--edition", "2021", "-Awarnings", "-Cpanic=abort", "-Ccodegen-units=1", "-Coverflow-checks=on", "-Cdebug-assertions=off"]
cs += [(f"rustc O{o}", R + [f"-Copt-level={o}"]) for o in "0123"]
pin = ["taskset", "-c", cpu] if cpu else []
F = sorted(glob.glob(os.path.dirname(os.path.abspath(__file__)) + "/*.rs")); T = {}; S = {}; W = tempfile.mkdtemp()
def text(p, own):
    r = subprocess.run(["nm", "-S", "--defined-only", p], capture_output=True, text=True).stdout.splitlines()
    s = [l.split() for l in r if len(l.split()) == 4 and l.split()[2] in "tT"]
    return sum(int(x[1], 16) for x in s if own in x[3])
for r in range(n):
    for f in F:
        k = os.path.basename(f)[:-3]
        for l, c in cs:
            t = time.perf_counter(); u0 = resource.getrusage(resource.RUSAGE_CHILDREN)
            subprocess.run(pin + c + [f, "-o", f"{W}/x"], check=True)
            u1 = resource.getrusage(resource.RUSAGE_CHILDREN)
            T.setdefault((l, k), []).append((time.perf_counter() - t, u1.ru_utime + u1.ru_stime - u0.ru_utime - u0.ru_stime))
            if r == 0: S[l, k] = text(f"{W}/x", k) if c[0] == "rustc" else None
print(f"{'':10} {'wall ms':>9} {'cpu ms':>9}   all {len(F)} programs, median of {n} rounds, one core")
res = {}
for l, _ in cs:
    w = sum(st.median(x[0] for x in T[l, os.path.basename(f)[:-3]]) for f in F) * 1e3; c = sum(st.median(x[1] for x in T[l, os.path.basename(f)[:-3]]) for f in F) * 1e3
    res[l] = (w, c, sum(v for (m, _), v in S.items() if m == l and v)); print(f"{l:10} {w:9.1f} {c:9.1f}   {res[l][2] or ''}")
if out: json.dump(res, open(out, "w"))

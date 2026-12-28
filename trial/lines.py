#!/usr/bin/env python3
"""Which source lines take the instructions of the new core, inlined ones included. On simbox, with $DERUST:
    lines.py CRATE..      EVENT as in where.py; ONLY=run,walk: only within these functions (as they are in the program); LINES=80
Per body: divided by the bodies that the new core read. The sum of all has to be near what perf stat counts, else samples were lost."""
import collections, os, re, subprocess, sys, tempfile
H = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [H, H + "/../tools"]; import real
EVENT, _, EACH = os.environ.get("EVENT", "instructions:u:200003").rpartition(":"); ONLY = [x for x in os.environ.get("ONLY", "").split(",") if x]; MOST = int(os.environ.get("LINES", "80"))
ROUNDS = int(os.environ.get("ROUNDS", "3"))
t = tempfile.mkdtemp(prefix="lines"); hits = collections.Counter(); took = 0
for n in sys.argv[1:]:
    c = real.Crate(t, n); bad = c.expand()
    if bad: print(n, bad); continue
    open(f"{t}/refused", "w").close(); c.compile("old"); took += real.bodies(c.compile("core", core={"CORE_REFUSED": f"{t}/refused"})[2])[0]; c.compile("old")
    w = [real.D, *c.words, *c.externs("old"), "--crate-type=lib", "-C", "borrowck=no", "-o", f"{t}/none.rlib", c.text, "-j", "1"]
    for _ in range(ROUNDS):
        subprocess.run(["perf", "record", "-q", "-m", "4096", "-c", EACH, "-e", EVENT, "-o", f"{t}/perf", *w], env={**os.environ, **c.env, "DERUST_CORE": "1", "CORE_SKIP": f"{t}/refused"}, capture_output=True)
        for l in subprocess.run(["perf", "script", "-i", f"{t}/perf", "-F", "ip,sym,symoff"], capture_output=True, text=True).stdout.splitlines():
            m = re.match(r"\s*([0-9a-f]+) (\S+)\+0x([0-9a-f]+)", l)
            if m: hits[m[2], int(m[3], 16)] += 1
table = {}
for l in subprocess.run(["nm", real.D], capture_output=True, text=True).stdout.splitlines():
    p = l.split()
    if len(p) == 3: table[p[2]] = int(p[0], 16)
keys = [k for k in hits if k[0] in table]; asked = "\n".join(hex(table[s] + o) for s, o in keys)
said = subprocess.run(["addr2line", "-a", "-i", "-f", "-C", "-e", real.D], input=asked, capture_output=True, text=True).stdout.split("\n0x"); each = int(EACH) / max(took, 1) / ROUNDS
line, outer, whole = collections.Counter(), collections.Counter(), collections.Counter()
short = lambda f: re.sub(r".*/(core|library|registry/src/[^/]+)/", "", re.sub(r" \(discriminator \d+\)", "", f))
name = lambda f: re.sub(r"<.*?>|\(.*", "", f.replace("{impl#", "{")).split("::")[-1]
for k, block in zip(keys, said):
    rows = block.splitlines()[1:]; frames = list(zip(rows[::2], rows[1::2])); n = hits[k]
    if not frames: continue
    fn = name(frames[-1][0]); whole[fn] += n
    if ONLY and fn not in ONLY: continue
    ours = [f for f in frames if re.search(r"/core/(body|traits|lower|src)/", f[1])] or frames
    line[f"{fn:18} {short(ours[0][1]):42} {name(ours[0][0])}"] += n
    for f in {(name(a), short(b).split(":")[0]) for a, b in frames}: outer[f] += n
print(f"{took} bodies, {sum(hits.values()) * each:.0f} of {EVENT} a body")
print("\nwith all that is inlined into them, a body")
for (f, where), n in outer.most_common(MOST): print(f"{n * each:9.1f}  {f:34} {where}")
print("\nby line, a body")
for f, n in line.most_common(MOST): print(f"{n * each:9.1f}  {f}")
subprocess.run(["rm", "-rf", t])

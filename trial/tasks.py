#!/usr/bin/env python3
"""What whole tasks of the new core cost, with all that they call. On simbox, with $DERUST: tasks.py CRATE..   Stacks are taken every 0.5 ms of cycles.
UNDER=a,b: only samples within each of these functions, and what is called there first. MOST=90 lines."""
import collections, os, re, subprocess, sys, tempfile
H = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [H, H + "/../tools"]; import real
UNDER = os.environ.get("UNDER"); MOST = int(os.environ.get("MOST", "90")); t = tempfile.mkdtemp(prefix="tasks"); whole, own, pairs = collections.Counter(), collections.Counter(), collections.Counter(); samples = 0; names = {}; stacks = []
for n in sys.argv[1:]:
    c = real.Crate(t, n); bad = c.expand()
    if bad: print(n, bad); continue
    open(f"{t}/refused", "w").close(); c.compile("old"); c.compile("core", core={"CORE_REFUSED": f"{t}/refused"}); c.compile("old")
    for core in {"DERUST_CORE": "1", "CORE_SKIP": f"{t}/refused"},:
        for _ in range(4):
            w = [real.D, *c.words, *c.externs("old"), "--crate-type=lib", "-C", "borrowck=no", "-o", f"{t}/none.rlib", c.text, "-j", "1"]
            subprocess.run(["perf", "record", "-q", "-m", "2048", "-c", "1000003", "-e", "cycles:u", "--call-graph", "dwarf,24576", "-o", f"{t}/perf", *w], env={**os.environ, **c.env, **core}, capture_output=True)
            text = subprocess.run(["perf", "script", "-i", f"{t}/perf", "-F", "ip,sym", "--no-inline"], capture_output=True, text=True, errors="replace").stdout
            for block in text.split("\n\n"):
                l = [m[1] for m in re.finditer(r"^\s*[0-9a-f]+ (.*)$", block, re.M)]
                if l: stacks.append(l)
raw = sorted({x for s in stacks for x in s}); said = subprocess.run(["c++filt", "-s", "rust"], input="\n".join(raw), capture_output=True, text=True).stdout.splitlines()
def short(d):
    while (e := re.sub(r"::<[^<>]*>", "", d)) != d: d = e
    d = re.sub(r"\[[0-9a-f]+\]", "", d)
    return re.sub(r"\[[0-9a-f]{12,16}\]|<derust::glob::G>|<(?=derust)|(?<=\w)>(?=::)", "", d)[:110]
names = dict(zip(raw, map(short, said)))
stacks = [[names[x] for x in s] for s in stacks]
print(f"{len(stacks)} samples of 1 M cycles in 4 runs; M cycles for all crates once")
for under in UNDER.split(",") if UNDER else [None]:
    whole, own, first = collections.Counter(), collections.Counter(), collections.Counter()
    for s in stacks:
        if under:
            at = max((i for i, x in enumerate(s) if x.endswith("::" + under)), default=None)
            if at is None: continue
            first[s[at - 1] if at else "itself"] += 1; s = s[: at + 1]
        own[s[0]] += 1
        for x in set(s): whole[x] += 1
    if under: print(f"\n#### {under}: {sum(first.values()) / 4:.1f}. Called first"); [print(f"{n / 4:8.1f}  {x}") for x, n in first.most_common(MOST // 3)]
    print("  with all that they call"); [print(f"{n / 4:8.1f} {own[x] / 4:7.1f}  {x}") for x, n in whole.most_common(MOST)]
subprocess.run(["rm", "-rf", t])

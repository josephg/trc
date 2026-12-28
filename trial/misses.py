#!/usr/bin/env python3
"""What the processor waits for, today and with the new core: misses of code and of data apart. On simbox (Zen 3), with $DERUST: misses.py CRATE.."""
import collections, os, re, subprocess, sys, tempfile
H = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [H, H + "/../tools"]; import real
# Raw numbers of Zen 3: 0x64 is who asks the second level, and how it ends.
SETS = ["instructions:u,cycles:u,stalled-cycles-frontend:u", "r0164:u,r0864:u,r0764:u,rf864:u", "branch-misses:u,bp_l1_tlb_miss_l2_tlb_hit:u,bp_l1_tlb_miss_l2_tlb_miss:u,ls_l1_d_tlb_miss.all:u", "instructions:k,cycles:k,page-faults"]
NAMES = {"r0164:u": "code, not in level 2", "r0864:u": "data, not in level 2", "r0764:u": "code, asked of level 2", "rf864:u": "data, asked of level 2"}
t = tempfile.mkdtemp(prefix="misses"); total = collections.defaultdict(lambda: [0, 0])
for n in sys.argv[1:]:
    c = real.Crate(t, n); bad = c.expand()
    if bad: print(n, bad); continue
    open(f"{t}/refused", "w").close(); c.compile("old"); c.compile("core", core={"CORE_REFUSED": f"{t}/refused"}); c.compile("old")
    for k, new in enumerate(({}, {"DERUST_CORE": "1", "CORE_SKIP": f"{t}/refused"})):
        for events in SETS:
            w = [real.D, *c.words, *c.externs("old"), "--crate-type=lib", "-C", "borrowck=no", "-o", f"{t}/none.rlib", c.text, "-j", "1"]
            s = subprocess.run(["perf", "stat", "-r5", "-x,", "-e", events, *w], env={**os.environ, **c.env, **new}, capture_output=True, text=True).stderr
            for x in re.finditer(r"^([^,]*),[^,]*,([\w:.-]+)", s, re.M):
                if x[1].isdigit(): total[x[2]][k] += int(x[1])
                else: total[x[2] + " " + x[1]][k] = 1
for e, (a, b) in total.items(): print(f"{NAMES.get(e, e):40} today {a / 1e6:9.2f} M  new {b / 1e6:9.2f} M  {(b - a) / 1e6:+9.2f}  x {b / max(a, 1):.2f}")
subprocess.run(["rm", "-rf", t])

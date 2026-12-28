"""Runs $DERUST on these crates, for the profile of pgo.sh."""
import os, sys, tempfile, subprocess
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import real
t = tempfile.mkdtemp(prefix="train"); core = os.environ.pop("DERUST_CORE", None)
for n in sys.argv[1:]:
    c = real.Crate(t, n); bad = c.expand()
    if bad: print(n, bad[:300]); continue
    c.compile("old")
    for _ in range(3): r = real.run([real.D, *c.words, *c.externs("old"), "--crate-type=lib", "-C", "borrowck=no", "-j1", "-o", f"{t}/x.rlib", c.text], {**c.env, **({"DERUST_CORE": "1"} if core else {})}, 300)
    print(n, "new" if core else "today", r[0])
subprocess.run(["rm", "-rf", t])

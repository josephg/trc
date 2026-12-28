"""TRIAL 0h: which fn of a wrong program is at fault: each in turn is left to today's reader. bisect.py CASE.."""
import os, re, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)) + "/../../../trial")
import world
from world import run
D = os.environ["DERUST"]; H = world.H; T = tempfile.mkdtemp()
run([D, "--edition", "2024", "--crate-type", "lib", "--crate-name", "lab", "--out-dir", T, f"{H}/cases/lab.rs"])
W = world.World(T, f"{H}/cases/lab.rs")
for c in sys.argv[1:]:
    p = f"{H}/cases/{c}.rs"; at, _ = W.of(p)
    def said(e): run([D, "-j1", "--edition", "2024", "--extern", f"lab={T}/liblab.rlib", p, "-o", f"{T}/x"], {"SLICE": at, **e}); return run([f"{T}/x"], {}, 10)[:2]
    right = said({"SLICE_OLD": "1"}); names = sorted(set(re.findall(r"fn (\w+)", open(p).read())))
    print(c, "wrong" if said({}) != right else "RIGHT", "| right without:", [n for n in names if said({"SLICE_NOT": n}) == right])

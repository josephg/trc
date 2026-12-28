"""TRIAL 0h: how long today's tables take to answer what core/lower asks, over programs of 0e. asked.py CASES.."""
import glob, os, re, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)) + "/../../../trial")
import world
from world import run
D = os.environ["DERUST"]; H = world.H; T = tempfile.mkdtemp()
run([D, "--edition", "2024", "--crate-type", "lib", "--crate-name", "lab", "--out-dir", T, f"{H}/cases/lab.rs"]); W = world.World(T, f"{H}/cases/lab.rs")
B = os.environ["BENCH"]; mine = [0] * 10; s = [0] * 12; bodies = 0; programs = 0
for f in sorted(glob.glob(f"{H}/{sys.argv[1]}")):
    at, _ = W.of(f)
    _, _, e = run([D, "-j1", "--edition", "2024", "--extern", f"lab={T}/liblab.rlib", f, "-o", f"{T}/x"], {"SLICE": at, "SLICE_ASKED": "1"}); programs += 1
    _, o, _ = run([B, *at.rsplit("/", 1), "asked"]); W.drop(at)
    mine = [a + int(b) for a, b in zip(mine, sum(re.findall(r"(\d+) of (\d+) ns", o), ()))] if "ASKED" in o else mine; mine_ns = None
    for l in re.findall(r"^ASKED (.*)$", e, re.M): bodies += 1; s = [a + int(b) for a, b in zip(s, l.split())]
print(programs, "programs", bodies, "bodies;", "; ".join(f"{w}: {s[2 * i]} asked, {s[2 * i + 1] / max(1, s[2 * i]):.0f} ns each" for i, w in enumerate(("terms (names by path: thrown away)", "types", "fields and variants", "fns (names by path)", "others", "in types: layouts"))))
print("the stand-in on the same programs:", "; ".join(f"{mine[2 * i]} asked, {mine[2 * i + 1] / programs:.0f} ns each" for i in range(5)))

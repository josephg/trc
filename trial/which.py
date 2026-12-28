"""which.py drop|box|unwind SEED: which fns make the program of a seed wrong: with only one new at a time, and with all but one."""
import sys, re, os
sys.argv = [sys.argv[0], sys.argv[1], "0", sys.argv[2]]; SEED = int(sys.argv[3])
try: exec(open(os.path.dirname(os.path.abspath(__file__)) + "/fuzz.py").read())
except SystemExit: pass
p = drop(SEED); f = f"{T}/w"; open(f + ".rs", "w").write(p); seen, why = W.of(f + ".rs", "which")
if not seen: sys.exit(why)
run(["rustc", "+1.101.0", "--edition=2024", "-Awarnings", f + ".rs", "-o", f + ".r"], t=100); want = run([f + ".r"])[:2]
names = sorted(set(re.findall(r"\bfn (\w+)", p)))
def right(no):
    c = run([D, "-j1", "--edition", "2024", f + ".rs", "-o", f + ".n"], {"SLICE": seen, "SLICE_NOT": ",".join(no), "VERIFY": "1"}, 100); r = run([f + ".n"]); return (r[:2] == want, r[0], sum(l.startswith("SLICE took") for l in c[2].splitlines()))
print("all new:", right([])); print("none new:", right(names))
for n in names:
    a, b = right([x for x in names if x != n]), right([n])
    if not a[0] or b[0]: i = p.index(f"fn {n}"); print(n, "alone:", a, "all but it:", b, "\n   ", p[i:].split("\n}" if re.match(r"f\d", n) else "\n")[0][:2500])

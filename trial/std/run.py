"""Programs with std and println! against rustc, with and without -O. LEAST: fewer bodies from the new reader fail."""
import subprocess, os, glob, tempfile, sys
D = os.environ["DERUST"]; T = tempfile.mkdtemp(); bad = took = miss = n = 0
H = os.path.dirname(os.path.abspath(__file__)) + "/" + os.environ.get("DIR", ".")
def run(c, e={}): p = subprocess.run(c, capture_output=True, env={**os.environ, **e}, timeout=100); return p.returncode, p.stdout.decode(errors="replace"), p.stderr.decode(errors="replace")
for f in sorted(glob.glob(H + "/*.rs")):
    for o in [], ["-O"]:
        r = run(["rustc", "+1.101.0", *o, "--edition=2024", "-Awarnings", f, "-o", T + "/r"])
        if r[0]: print(f, r[2][-900:]); bad += 1; break
        c = run([D, "-j1", *o, "--edition", "2024", f, "-o", T + "/n"], {"SLICE": f, "VERIFY": "1"}); n += 1
        l = [x for x in c[2].splitlines() if x.startswith("SLICE")]
        if not o: took += sum("took" in x for x in l); miss += sum("missing" in x for x in l); print("\n".join(x for x in l if "took" not in x))
        if c[0]: print("BUILD", f, o, c[2][-900:]); bad += 1; continue
        a, b = run([T + "/r"]), run([T + "/n"])
        if a[:2] != b[:2]: bad += 1; print("DIFFERS", f, o, a[:2], b)
least = int(os.environ.get("LEAST", 0))
print(f"RESULT std: builds {n} wrong {bad} bodies new {took} old {miss} least {least}"); sys.exit(bad > 0 or took < least)

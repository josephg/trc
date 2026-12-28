"""What the new way costs beside today's reader, for the same bodies: instructions of the compiler, by phase; and flags."""
import subprocess, os, glob, tempfile, collections, sys
D = os.environ["DERUST"]; H = os.path.dirname(os.path.abspath(__file__)); T = tempfile.mkdtemp()
def run(c, e={}): p = subprocess.run(c, capture_output=True, env={**os.environ, **e}, timeout=100); return p.returncode, p.stderr.decode(errors="replace")
run([D, "--edition", "2024", "--crate-type", "lib", "--crate-name", "lab", "--out-dir", T, H + "/cases/lab.rs"])
LAB = glob.glob(T + "/*.rlib")[0]
def costs(f, old):
    best = {}
    for _ in range(3):
        c, e = run([D, "-j1", "--edition", "2024", "--extern", "lab=" + LAB, f, "-o", T + "/x"], {"SLICE": f, "SLICE_COST": "1", "SLICE_TRUST": "1", **({"SLICE_OLD": "1"} if old else {})})
        nth = collections.Counter()
        for l in e.splitlines():
            if l.startswith("COST "):
                _, what, name, *n = l.split(); n = list(map(int, n)); k = (name, nth[name]); nth[name] += 1
                # One that came to today's reader after all is not compared.
                if (what == "old") == old and (k not in best or sum(n[:4]) < sum(best[k][:4])): best[k] = n
    return best
def table(title, rows):
    s = [sum(r[0][i] for r in rows) for i in range(8)]; o = [sum(r[1][i] for r in rows) for i in range(8)]; n = len(rows)
    if not n: return
    new, old = s[0] + s[1] + s[3], o[1] + o[3]
    q = sorted((a[0] + a[1] + a[3]) / max(1, b[1] + b[3]) for a, b in rows)
    print(f"{title:16} bodies {n:5} new: check {s[0]//n:7} lower {s[1]//n:6} (names {s[2]//n}) finish {s[3]//n:6} | old: read {o[1]//n:7} finish {o[3]//n:6} | new/old {new/old:.2f}, by body p10 {q[n//10]:.2f} median {q[n//2]:.2f} p90 {q[n*9//10]:.2f} | lower/old {s[1]/old:.2f} | flags {s[4]} {o[4]} sets {s[5]} {o[5]} nodes {s[6]} {o[6]} insts {s[7]} {o[7]}")
sets = {"gen": "cases/gen*.rs", "hard": "cases/hard*.rs", "std": "std/*.rs"}
for k, g in sets.items():
    rows = []
    for f in sorted(glob.glob(f"{H}/{g}"))[:int(os.environ.get("MAX", 100))]:
        a, b = costs(f, False), costs(f, True)
        rows += [(a[x], b[x]) for x in a if x in b]
    table(k, rows)
    for lo, hi in (0, 30), (30, 100), (100, 400), (400, 10**9): table(f"  {lo}-{hi if hi < 10**9 else ''} insts", [r for r in rows if lo <= r[1][7] < hi])

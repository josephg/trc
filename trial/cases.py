import subprocess, os, glob, collections, tempfile, sys
from concurrent.futures import ThreadPoolExecutor
D = os.environ["DERUST"]; H = os.path.dirname(os.path.abspath(__file__)); T = tempfile.mkdtemp()
def run(cmd, env=None, t=60):
    try:
        p = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env={**os.environ, **(env or {})}, timeout=t); return p.returncode, p.stdout.decode(errors="replace"), p.stderr.decode(errors="replace")
    except subprocess.TimeoutExpired: return 99, "", "timeout"
run(["rustc", "+1.101.0", "--edition=2024", "--crate-type=rlib", "--crate-name=lab", "-o", f"{T}/liblab.rlib", f"{H}/cases/lab.rs"])
print(run([D, "--edition", "2024", "--crate-type", "lib", "--crate-name", "lab", "--out-dir", f"{T}/d", f"{H}/cases/lab.rs"])[::2])
lib = (glob.glob(f"{T}/d/*lab*") or ["?"]); print(lib)
lib = next((x for x in lib if x.endswith(".rlib")), lib[0])
def one(p):
    n = os.path.basename(p)[:-3]; r = {}
    if run(["rustc", "+1.101.0", "--edition=2024", "-Awarnings", "--extern", f"lab={T}/liblab.rlib", p, "-o", f"{T}/{n}.r"])[0]: return n, "rustc", "", []
    c, o, e = run([D, "-j1", "--edition", "2024", "--extern", f"lab={lib}", p, "-o", f"{T}/{n}.n"], {"SLICE": p, "VERIFY": "1"})
    log = [l for l in e.splitlines() if l.startswith("SLICE ")]
    if c: return n, "build", e[-900:], log
    a, b = run([f"{T}/{n}.r"], t=10), run([f"{T}/{n}.n"], t=10)
    return n, "same" if a[:2] == b[:2] else "differs", f"{a[:2]} {b[:2]}"[:400], log
kinds = {}
with ThreadPoolExecutor(int(os.environ.get("CORES", 4))) as pool:
    for n, what, say, log in pool.map(one, sorted(glob.glob(f"{H}/cases/[hg]*.rs"))):
        k = kinds.setdefault(n[:3], (collections.Counter(), collections.Counter(), []))
        took = sum(l.startswith("SLICE took") for l in log); k[0][what] += 1; k[0]["took"] += took; k[0]["programs with some"] += took > 0
        for l in log:
            if l.startswith("SLICE missing"): k[1][l.split(": ", 1)[1][:50]] += 1
        if what in ("differs", "build"): k[2].append((n, what, say, [l for l in log if "took" in l][:6]))
for k, (a, b, c) in kinds.items():
    print(k, dict(a)); print("   missing", b.most_common(25)); print(len(c))
    for x in c[:12]: print("   ", *x)

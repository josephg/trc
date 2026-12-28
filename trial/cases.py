"""Programs of the lab against rustc: output and exit code, with and without -O, and again with a panic at the n-th
`tick()`. Fails if a program differs, or if fewer bodies than LEAST came from the new reader."""
import json, os, glob, collections, tempfile, sys, world
from world import run
from concurrent.futures import ThreadPoolExecutor
D = os.environ["DERUST"]; H = os.path.dirname(os.path.abspath(__file__)); T = tempfile.mkdtemp()
WHAT = sys.argv[1:] or ["cases/gen*.rs", "cases/hard*.rs"]
STEP = "STEP" in os.environ; LEAST = int(os.environ.get("LEAST", 0)); SHOW = int(os.environ.get("SHOW", 12))
r = run(["rustc", "+1.101.0", "--edition=2024", "--crate-type=rlib", "--crate-name=lab", "-o", f"{T}/liblab.rlib", f"{H}/cases/lab.rs"])
if r[0]: sys.exit("rustc and lab.rs: " + r[2])
def lab(o):
    r = run([D, *o, "--edition", "2024", "--crate-type", "lib", "--crate-name", "lab", "--out-dir", f"{T}/d{len(o)}", f"{H}/cases/lab.rs"])
    l = [x for x in glob.glob(f"{T}/d{len(o)}/*lab*") if x.endswith(".rlib")]
    if r[0] or not l: sys.exit("lab.rs: " + r[2])
    return l[0]
# Wrong for a reason that has a name, and is not the translation's: told apart, never hidden.
KNOWN = {"hard196": "world: one name with two meanings in one body (items in blocks)",
    "hard198": "world: rustc's expanded text has lost the hygiene of macros"}
W = world.World(T, f"{H}/cases/lab.rs")
LIB = {(): lab([]), ("-O",): lab(["-O"])}
def one(p):
    n = os.path.basename(p)[:-3]
    # Without checks for overflow both, with -O.
    for o in LIB:
        if run(["rustc", "+1.101.0", *o, "--edition=2024", "-Awarnings", "--extern", f"lab={T}/liblab.rlib", p, "-o", f"{T}/{n}.r{len(o)}"])[0]: return n, "rustc refuses", "", [], 0
    log, runs, bad = [], 0, None
    def wanted(o):
        exe = f"{T}/{n}.r{len(o)}"; want = {0: run([exe], t=10)}
        if "tick()" in open(p).read():
            k = 1
            while k <= (80 if STEP else 256):
                want[k] = run([exe], {"LAB_TICK": str(k)}, 10)
                if want[k][0] == 0: del want[k]; break
                k = k + 1 if STEP else k * 2
        return want
    old = []; at, why = W.of(p)
    if not at: return n, "no world", why, [], 0
    for o in LIB:
        c, _, e = run([D, "-j1", *o, "--edition", "2024", "--extern", f"lab={LIB[o]}", p, "-o", f"{T}/{n}.n"], {"SLICE": at, "VERIFY": "1"})
        l = [l for l in e.splitlines() if l.startswith("SLICE ")]
        if not o: log = l
        if c: bad = bad or ("build", " ".join(o) + e[-700:]); continue
        for k, a in wanted(o).items():
            b = run([f"{T}/{n}.n"], {"LAB_TICK": str(k)}, 10); runs += 1
            if STEP and a[:2] != b[:2]: old.append(k)
            if a[:2] != b[:2] and not bad:
                i = next((i for i, (x, y) in enumerate(zip(a[1], b[1])) if x != y), min(len(a[1]), len(b[1])))
                bad = ("differs", f"{o} tick {k} exits {a[0]} {b[0]} at {i}: {a[1][max(0, i - 60):i + 40]!r} {b[1][max(0, i - 60):i + 40]!r} {b[2][-150:]}")
    if STEP:
        # Does today's reader do as rustc?
        run([D, "-j1", "--edition", "2024", "--extern", f"lab={LIB[()]}", p, "-o", f"{T}/{n}.o"])
        l = [k for k, a in wanted(()).items() if run([f"{T}/{n}.o"], {"LAB_TICK": str(k)}, 10)[:2] != a[:2]]
        print(f"   {n}: new reader wrong at ticks {old}, today's at {l}")
    if not bad: W.drop(at)
    for x in ("n", "r0", "r1"):
        try: os.remove(f"{T}/{n}.{x}")
        except OSError: pass
    return n, bad[0] if bad else "same", bad[1] if bad else "", log, runs
WHERE = {}; kinds = {}; total = collections.Counter()
files = sorted(f for w in WHAT for f in glob.glob(f"{H}/{w}"))
with ThreadPoolExecutor(int(os.environ.get("CORES", 4))) as pool:
    for n, what, say, log, runs in pool.map(one, files):
        a, b, c = kinds.setdefault(n.rstrip("0123456789"), (collections.Counter(), collections.Counter(), []))
        took = sum(l.startswith("SLICE took") for l in log); miss = [l for l in log if l.startswith("SLICE missing")]
        a[what] += 1; a["runs compared"] += runs; a["bodies new"] += took; a["bodies old"] += len(miss); a["programs all new"] += took > 0 and not miss
        a["changed"] += sum(l.startswith("SLICE changed") for l in log)
        for l in miss: b[l.split(": ", 1)[1][:90]] += 1; WHERE.setdefault(l.split(": ", 1)[1][:90], []).append(n + " " + l.split()[2])
        if what == "differs" and n in KNOWN: a["same"] += 0; a["known"] += 1; a["differs"] -= 1; print("   known:", n, KNOWN[n]); continue
        if what != "same": c.append((n, what, say, [l.split(" lab")[0][6:] for l in log if "took" in l or "changed" in l][:12], [l[6:] for l in miss]))
        if any(l.startswith("SLICE world") for l in log): a["not in the lab's world"] += 1
for k, (a, b, c) in kinds.items():
    print("==", k, dict(a)); total += a
    print("   missing", b.most_common(20))
    for x in c[:SHOW]: print("   ", *x)
for k, l in WHERE.items(): print("   old:", k, "in", *l[:6])
wrong = sum(len(c) for _, _, c in kinds.values()); why = collections.Counter()
for _, b, _ in kinds.values(): why += b
print("SUM", json.dumps(dict(valid=len(files) - total["rustc refuses"], wrong=wrong, known=total["known"], new=total["bodies new"], old=total["bodies old"], why=why.most_common())))
print("most memory in MB, output in MB, by whom:", world.MOST)
print(f"RESULT programs {len(files)} wrong {wrong} bodies new {total['bodies new']} of {total['bodies new'] + total['bodies old']}, least {LEAST}")
sys.exit(1 if wrong or not files or total["bodies new"] < LEAST else 0)

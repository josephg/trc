"""TRIAL 0h, on simbox: today's compiler and core/lower on the same bodies, by turns in one job, on one core. Nothing else may run.

    beside_today.py ROUNDS

Today's compiler is the one of designs/report/causes, with its way to leave out bodies: the phase with the bodies of a class, less that without any, plus
what empty ones cost. It checks and writes instructions. The bench gives what a lowering takes for the same bodies."""
import collections, json, os, re, statistics as st, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__)); CORE = os.path.abspath(HERE + "/../.."); ROOT = os.path.dirname(CORE)
J = "/scratch/derust/joined"; CAUSES = "/scratch/derust/causes-final"; TODAY = f"{CAUSES}/work/bin/today"; W = os.path.abspath("target/beside"); os.makedirs(W, exist_ok=True)
env = dict(os.environ, J=J, RUSTFLAGS="-Ctarget-cpu=znver3 -Awarnings")
subprocess.run(["cargo", "build", "--release", "-q", "-p", "derust-lower-bench", "--target-dir", "target/lower"], cwd=CORE, env=env, check=True); BENCH = f"{CORE}/target/lower/release/derust-lower-bench"
# The texts, by the scripts of the report, with the classes besides.
source = open(f"{CAUSES}/report/causes/scripts/prepare.py").read().replace('"short": lambda t, r: r and t <= 23}', '**{f"class{i}": (lambda t, r, a=a, b=b: r and a <= t <= b) for i, (a, b) in enumerate([(0, 23), (24, 125), (126, 467), (468, 1 << 40)])}}')
source = source.replace('"calls": {}}', '"calls": {}, "each": [sum(r and a <= t <= b for _, _, t, r, _ in bodies) for a, b in [(0, 23), (24, 125), (126, 467), (468, 1 << 40)]]}').replace("os.path.abspath(__file__)", repr(f"{CAUSES}/report/causes/scripts/prepare.py"))
source = source.replace("    path = f\"{folder}/{name}-empty.rs\"", "    plan[name][\"calls\"][\"whole\"] = words\n    path = f\"{folder}/{name}-empty.rs\"")
open(f"{W}/prepare.py", "w").write(source); done = subprocess.run([sys.executable, f"{W}/prepare.py", TODAY, f"{W}/texts"], cwd=f"{CAUSES}/work/today", env=env, capture_output=True, text=True); print(done.stdout[-200:], done.stderr[-1500:])
plan = json.load(open(f"{W}/texts/plan.json")); KINDS = ["whole", "right", "none", "empty", "class0", "class1", "class2", "class3"]; today, lower = collections.defaultdict(list), collections.defaultdict(list); reads = collections.defaultdict(list); whole = collections.defaultdict(list); some = collections.defaultdict(list)
FULL = {n[:-0 or None].split("@")[0]: n for n in os.listdir(f"{J}/same")}
for round in range(int(sys.argv[1])):
    for crate, p in plan.items():
        for kind in KINDS if round % 2 else KINDS[::-1]:
            said = subprocess.run(["taskset", "-c", "2", *p["calls"][kind], "--time", "-j", "1"], cwd=p["folder"], env=p["env"], capture_output=True, text=True, errors="replace").stderr
            line = [l for l in said.splitlines() if " | total " in l]
            if not line: print("FAILED", crate, kind, said[-300:]); continue
            today[crate, kind].append(1000 * float(re.search(r"bodies ([\d.]+)", line[-1])[1]))
            if kind == "whole": whole[crate].append(float(re.search(r"total ([\d.]+)", line[-1])[1]))
        def bench(share): return json.loads(re.sub(r'"done": (\[[^]]*\])', lambda m, n=iter(range(9)): f'"done{next(n)}": {m[1]}', subprocess.run(["taskset", "-c", "2", BENCH, f"{J}/out", FULL[crate], "turn", f"{J}/same/{FULL[crate]}"], capture_output=True, text=True, env=dict(os.environ, SHARE=str(share))).stdout))
        some[crate].append(sum(bench(33)["first"]) / 1e6); r = bench(100)
        reads[crate].append(r["read"])
        for i, way in enumerate(("first", "laid", "known", "kept")): lower[crate, way].append((r[way], r[f"done{i}"]))
def t(crate, kind, n): g = lambda k: st.median(today[crate, k]); return (g(kind) - g("none")) / n + (g("empty") - g("none")) / 5000 if n else 0
def l(crate, way, i=None):
    f = (lambda x: (sum(x[0]), sum(x[1]))) if i is None else (lambda x: (x[0][i], x[1][i]))
    return st.median(f(x)[0] / max(1, f(x)[1]) for x in lower[crate, way]) / 1000
print(f"µs a body, {sys.argv[1]} rounds. today: checks and writes instructions | core/lower: first, with layouts there, with all known, from kept code | share of today's: first, laid, known, kept | done of bodies")
sums = collections.Counter(); out = {"tokio", "serde_core"}
for crate, p in plan.items():
    a = t(crate, "right", p["bodies"]); b = [l(crate, w) for w in ("first", "laid", "known", "kept")]; done = sum(lower[crate, "known"][0][1])
    print(f"{crate:16} {p['bodies']:5} | {a:6.2f} | " + " ".join(f"{x:5.2f}" for x in b) + " | " + " ".join(f"{100 * x / a:4.0f} %" for x in b) + f" | {done}, read {st.median(reads[crate]) / 1000:.1f}")
    if crate not in out: sums["n"] += p["bodies"]; sums["today"] += a * p["bodies"]; [sums.update({w: x * p["bodies"]}) for w, x in zip(("first", "laid", "known", "kept"), b)]
a = sums["today"] / sums["n"]; print(f"{'nine crates':16} {sums['n']:5} | {a:6.2f} | " + " ".join(f"{sums[w] / sums['n']:5.2f}" for w in ("first", "laid", "known", "kept")) + " | " + " ".join(f"{100 * sums[w] / sums['today']:4.0f} %" for w in ("first", "laid", "known", "kept")))
print("by length in tokens, nine crates")
for i, name in enumerate(("up to 23", "up to 125", "up to 467", "longer")):
    s = collections.Counter()
    for crate, p in plan.items():
        n = p["each"][i]
        if crate in out or not n: continue
        s["n"] += n; s["today"] += n * t(crate, f"class{i}", n)
        for w in ("first", "laid", "known", "kept"): s[w] += n * l(crate, w, i)
    print(f"{name:16} {s['n']:5} | {s['today'] / s['n']:6.2f} | " + " ".join(f"{s[w] / s['n']:5.2f}" for w in ("first", "laid", "known", "kept")) + " | " + " ".join(f"{100 * s[w] / s['today']:4.0f} %" for w in ("first", "laid", "known", "kept")))

print("whole crates as cargo calls today's compiler, ms on one thread | core/lower for all bodies that are right, first time | for a third of them | share of the whole crate")
rows = []
for crate, p in plan.items():
    w = st.median(whole[crate]); a = l(crate, "first") * sum(lower[crate, "first"][0][1]) / 1000; b = st.median(some[crate]); rows.append((100 * a / w, 100 * b / w))
    print(f"{crate:16} {w:7.1f} | {a:6.2f} | {b:6.2f} | {100 * a / w:4.1f} %, {100 * b / w:4.1f} %")
print("median", *(f"{st.median(r[i] for r in rows):.1f} %" for i in (0, 1)), "worst", *(f"{max(r[i] for r in rows):.1f} %" for i in (0, 1)))

"""dropfuzz's and tempfuzz's programs, rustc as the judge. usage: fuzz.py drop|box|unwind|temp COUNT [SEED]. LEAST as in cases.py"""
import os, re, tempfile, collections, sys
from concurrent.futures import ThreadPoolExecutor
H = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, H + "/../tools")
import dropfuzz as F, types
# It runs when it is imported; only its fns are wanted.
P = types.ModuleType("tempfuzz"); exec(re.sub(r"\n(if __name__.*\n\s+)?(sys\.exit\()?main\(\)\)?\s*$", "\n", open(H + "/../tools/tempfuzz.py").read()), P.__dict__)
D = os.environ["DERUST"]; T = tempfile.mkdtemp(); KIND, N = sys.argv[1], int(sys.argv[2]); S = int(sys.argv[3]) if len(sys.argv) > 3 else 0
import world; from world import run
W = world.World(T)
if KIND == "box":
    F.BOX = True; F.TYPES += [f"Box<{t}>" for t in F.BOXED] + ["Vec<D>", "Vec<D>"]
    for l in (F.READS, F.PARTS): l.update({f"Box<{t}>": l[t] for t in F.BOXED})
F.OVER = True
def drop(seed):
    p = F.program(seed).replace('extern "C" {', 'unsafe extern "C" {')
    return F.unwinding(p, seed & 1) if KIND == "unwind" else p
def temp(seed): return P.text_of(P.valid_lines(P.program(seed), ["--edition", "2024"], f"{T}/t{seed}.rs", f"{T}/t{seed}"))
# Faults of core/body that have a name (CORE.md, 6, and my report): what a fn has in it that one of them makes wrong.
KNOWN = [(r"format_args!|fa!", "arguments of format_args!"), (r"<Option<_>>::Some|<m::E<_>>::A|AE::A", "constructor named by a type"), (r"&(mut )?\*&", "reborrow"), (r"'a: \{", "labelled block")]
FNS = collections.Counter()
def one(seed):
    p = (temp if KIND == "temp" else drop)(seed); f = f"{T}/{seed}"
    W.last[seed] = p; open(f + ".rs", "w").write(p); log, bad, known = [], None, False
    for o in [], ["-O"]:
        r = run(["rustc", "+1.101.0", *o, "--edition=2024", "-Awarnings", f + ".rs", "-o", f + ".r"], t=100)
        if r[0]: return seed, "rustc refuses", r[2][:200], []
        if not o:
            seen, why = W.of(f + ".rs", f"p{seed}")
            if not seen: return seed, "no world", why, []
        c = run([D, "-j1", *o, "--edition", "2024", f + ".rs", "-o", f + ".n"], {"SLICE": seen, "VERIFY": "1"}, 100)
        if not o: log = [l for l in c[2].splitlines() if l.startswith("SLICE")]
        if c[0]: bad = bad or ("build", str(o) + c[2][-500:]); continue
        a, b = run([f + ".r"]), run([f + ".n"])
        if "timeout" in (a[0], b[0]):
            k = min(len(a[1]), len(b[1])); same = a[0] == b[0] and a[1][:k] == b[1][:k]
        else: same = a[:2] == b[:2]
        if not same and KIND == "temp":
            # Each fn writes a line of its own, so each that differs is told by itself, with its cause if that has a name.
            x, y = ({l.split(":")[0]: l for l in r[1].split("\n")} for r in (a, b)); left = []
            for n in x:
                if x[n] == y.get(n): continue
                i = p.find(f"fn {n}("); who = p[i:p.find("\n", i)] if n.startswith("f") and i >= 0 else ""; cause = next((c for k, c in KNOWN if who and re.search(k, who)), None)
                if not o: FNS[cause or "unknown"] += 1
                if not cause: left.append(f"{x[n]!r} {y.get(n)!r} {who}")
            if a[0] != b[0] or left: bad = bad or ("differs", f"{o} exits {a[0]} {b[0]}\n      " + "\n      ".join(left))
            else: known = True
        elif not same and not bad:
            k = next((k for k, (x, y) in enumerate(zip(a[1], b[1])) if x != y), 0); line = a[1][:k].count("\n")
            at = a[1][:k].rfind("|\n"); nth = a[1][at + 2 if at >= 0 else 0:k].count("\n")
            name = (re.findall(r"\b(f\d+)\(", p[p.index("fn run()" if KIND == "unwind" else "fn main()"):]) + ["f?"] * 99)[nth]
            i = p.find(f"fn {name}("); who = p[i:p.find("\n}", i)]
            bad = "differs", f"{o} exits {a[0]} {b[0]} at {k}: {a[1][max(0, k - 50):k + 40]!r} {b[1][max(0, k - 50):k + 40]!r} \n{who[:3000]}"
    if not bad:
        W.drop(seen)
        for x in "rs", "r", "n": os.path.exists(f"{f}.{x}") and os.remove(f"{f}.{x}")
    return seed, *(bad or ("known" if known else "same", "")), log
SEEN = collections.Counter(); W.last = {}
C, M, took, old = collections.Counter(), collections.Counter(), 0, 0
with ThreadPoolExecutor(int(os.environ.get("CORES", 4))) as pool:
    for seed, what, say, log in pool.map(one, range(S, S + N)):
        C[what] += 1; took += sum(l.startswith("SLICE took") for l in log); old += sum("missing" in l for l in log)
        for l in log:
            if "ERRORS" in l and SEEN[l.split(": ", 1)[1]] < 3:
                SEEN[l.split(": ", 1)[1]] += 1; i = W.last.get(seed, "").find(f"fn {l.split()[2][:-1]}"); print("  ", seed, l, "\n", W.last.get(seed, "")[i:i + 900].split("\n}")[0])
            if "missing" in l: M[re.sub(r"\d+", "N", l.split(": ", 1)[1])[:90]] += 1
            elif " lost " in l or " two bodies " in l or "changed" in l: M[l[:140]] += 1
        if what not in ("same", "known", "rustc refuses"): print("  ", seed, what, say)
if FNS: print("fns that differ, by cause:", dict(FNS))
print(dict(C)); print(M.most_common(25))
print("most memory in MB, output in MB, by whom:", world.MOST)
wrong = C["differs"] + C["build"] + C["no world"]; least = int(os.environ.get("LEAST", 0))
print(f"RESULT {KIND} programs {N} wrong {wrong} bodies new {took} old {old} least {least}"); sys.exit(wrong > 0 or took < least or not C["same"] + C["known"])

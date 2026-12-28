"""shrink.py drop|box|unwind SEED FN [SECONDS]: makes the fn of a seed's program smaller, as long as rustc accepts it and the new one
does something else than rustc's. Prints what is left of the fn, and both outputs."""
import sys, re, os, time
ARGS = sys.argv[1:]; sys.argv = [sys.argv[0], ARGS[0], "0", ARGS[1]]
try: exec(open(os.path.dirname(os.path.abspath(__file__)) + "/fuzz.py").read())
except SystemExit: pass
FN = ARGS[2]; END = time.time() + float(ARGS[3] if len(ARGS) > 3 else 240); p = drop(int(ARGS[1])); N = [0]
i = p.index(f"fn {FN}("); j = p.index("\n}", i) + 2; HEAD_, BODY, TAIL = p[:i], p[i:j], p[j:]
names = sorted(set(re.findall(r"\bfn (\w+)", p)) - {FN})
# Only this fn is called.
TAIL = "\n".join(l for l in TAIL.split("\n") if not re.search(r"while i < 12 .*sink\(f\d\(", l) or f"sink({FN}(" in l)
def bad(body, key):
    f = f"{T}/s{key}"; open(f + ".rs", "w").write(HEAD_ + body + TAIL)
    if run(["rustc", "+1.101.0", "--edition=2024", "-Awarnings", f + ".rs", "-o", f + ".r"], t=60)[0]: return None
    seen, _ = W.of(f + ".rs", f"s{key}")
    if not seen: return None
    c = run([D, "-j1", "--edition", "2024", f + ".rs", "-o", f + ".n"], {"SLICE": seen, "SLICE_NOT": ",".join(names), "VERIFY": "1"}, 60)
    if c[0] or f"SLICE took {FN} " not in c[2]: return None
    a, b = run([f + ".r"], t=10), run([f + ".n"], t=10); return (a, b) if a[:2] != b[:2] and "timeout" not in (a[0], b[0]) else None
def pairs(s):
    st, out = [], []
    for k, ch in enumerate(s):
        if ch in "([{": st.append(k)
        elif ch in ")]}" and st: out.append((st.pop(), k))
    return out
def cuts(s):
    out = []
    for a, b in pairs(s):
        inner = s[a + 1:b]; out.append(s[:a + 1] + s[b:])
        if s[a] == "{": out.append(s[:a] + inner.strip() + s[b + 1:]) if ";" not in inner and "=>" not in inner else None
        d, last, parts = 0, 0, []
        for k, ch in enumerate(inner):
            d += (ch in "([{") - (ch in ")]}")
            if d == 0 and (ch in ";," or ch == "}" and inner[k + 1:k + 2] != ","): parts.append((last, k + 1)); last = k + 1
        parts.append((last, len(inner))); out += [s[:a + 1] + inner[:x] + inner[y:] + s[b:] for x, y in parts if inner[x:y].strip()]
        # A whole expression in brackets in the place of what is around it.
    for a, b in pairs(s):
        for c, d in pairs(s):
            if a < c and d < b and s[a] == "{" and s[c] == "{" and b - a < 4 * (d - c): out.append(s[:a] + s[c:d + 1] + s[b + 1:])
    for m in re.finditer(r" (if|\|) [^|{}]*?(?= =>| \| )", s): out.append(s[:m.start()] + s[m.end():])
    out.append(re.sub(r"\(\((.*)\)\)", r"(\1)", s, 1)); return sorted({x for x in out if len(x) < len(s)}, key=len)
if not bad(BODY, "x"): sys.exit("not wrong by itself")
CPU = int(os.environ.get("CORES", 8))
with ThreadPoolExecutor(CPU) as pool:
    again = True
    while again and time.time() < END:
        again = False; l = cuts(BODY)
        for k in range(0, len(l), CPU):
            if time.time() > END: break
            hit = next((c for c, r in zip(l[k:k + CPU], pool.map(bad, l[k:k + CPU], range(CPU))) if r), None)
            if hit: BODY = hit; again = True; break
print("LEFT", BODY); r = bad(BODY, "x"); print(*[(x[0], x[1][-600:]) for x in r], sep="\n")

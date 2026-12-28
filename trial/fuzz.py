"""dropfuzz's and tempfuzz's programs, rustc as the judge. The lab gets the same program without what it can't read: the
fns named in NOT, whose bodies stay with today's reader. usage: fuzz.py drop|box|unwind|temp COUNT [SEED]. LEAST as in cases.py"""
import subprocess, os, re, tempfile, collections, sys
from concurrent.futures import ThreadPoolExecutor
H = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, H + "/../tools")
import dropfuzz as F, types
# It runs when it is imported; only its fns are wanted.
P = types.ModuleType("tempfuzz"); exec(re.sub(r"\n(if __name__.*\n\s+)?(sys\.exit\()?main\(\)\)?\s*$", "\n", open(H + "/../tools/tempfuzz.py").read()), P.__dict__)
D = os.environ["DERUST"]; T = tempfile.mkdtemp(); KIND, N = sys.argv[1], int(sys.argv[2]); S = int(sys.argv[3]) if len(sys.argv) > 3 else 0
MOST = {}
def run(c, e={}, t=20):
    """A program gets no more than 2 GB of memory; it and the compilers may write 400 MB. Who used how much is kept."""
    import resource as R, time
    ours = c[0] in ("rustc", D); kind = os.path.basename(c[0]).split(".")[-1] if not ours else os.path.basename(c[0])
    def limits():
        if not ours: R.setrlimit(R.RLIMIT_AS, (2 << 30, 2 << 30))
        R.setrlimit(R.RLIMIT_FSIZE, (400 << 20, 400 << 20))
    out = tempfile.TemporaryFile(dir=T); err = tempfile.TemporaryFile(dir=T)
    p = subprocess.Popen(c, stdout=out, stderr=err, env={**os.environ, **e}, preexec_fn=limits); end = time.time() + t; code = None
    while True:
        pid, status, use = os.wait4(p.pid, os.WNOHANG)
        if pid: break
        if time.time() > end: p.kill(); _, status, use = os.wait4(p.pid, 0); code = "timeout"; break
        time.sleep(0.004)
    p.returncode = os.waitstatus_to_exitcode(status); code = code or p.returncode
    m = (use.ru_maxrss >> 10, os.fstat(out.fileno()).st_size >> 20, " ".join(c[-3:]))
    if m[0] > MOST.get(kind, (0,))[0]: MOST[kind] = m
    out.seek(0); err.seek(0); o, r = out.read(30 << 20), err.read(5 << 20); out.close(); err.close()
    return code, o, r.decode(errors="replace")
if KIND == "box":
    F.BOX = True; F.TYPES += [f"Box<{t}>" for t in F.BOXED] + ["Vec<D>", "Vec<D>"]
    for l in (F.READS, F.PARTS): l.update({f"Box<{t}>": l[t] for t in F.BOXED})
F.OVER = True
def drop(seed):
    p = F.program(seed).replace('extern "C" {', 'unsafe extern "C" {')
    if KIND == "unwind": p = F.unwinding(p, seed & 1)
    out, skip = [], ["ch", "c", "main"]
    for l in p.replace("std::ops::", "").split("\n"):
        if l.startswith(("unsafe extern", "static mut SEED", "#!", "extern")): continue
        l = re.sub(r"^static mut EV.*?; ", "", l)
        if l.startswith("fn ch("): l = "fn ch(c: i32) { }"
        elif l.startswith("fn c()"): l = "fn c() -> bool { true }"
        elif "let _z = z[" in l:
            skip.append(re.search(r"fn (\w+)", l)[1]); l = re.sub(r"let z = \[0u8; 1\]; let _z = z\[unsafe .*?\} \}\]; ", "", l)
        out.append(l)
    t = "\n".join(out)
    i = t.find("fn main() {")
    if KIND == "unwind": t = t[:i] + t[t.index("fn run() {", i):]; t = re.sub(r"\n[^\n]*resume_unwind[^\n]*", "", t); skip += ["run"] if seed & 1 else []
    return p, t, skip
TEMP = """struct R(u32);
impl Drop for R { fn drop(&mut self) { print!("{} ", self.0); } }
impl R { fn me(&self) -> &R { self } }
struct S<T> { a: T, b: u8 } struct T<X>(X, u8); enum E<T> { A(T), B { x: T } }
fn id<X>(x: X) -> X { x }
fn yes() -> bool { true }
macro_rules! ex { ($e:expr) => { $e } }
"""
def temp(seed):
    lines = P.valid_lines(P.program(seed), ["--edition", "2024"], f"{T}/t{seed}.rs", f"{T}/t{seed}")
    ok = [l for l in lines if not re.search(r"::|pin!|pn!|fa!|tt!|own!|call!|format_args|TT\(|AA\(|AE|AS|r#|unsafe|&raw", l)]
    return P.text_of(ok), TEMP + "\n".join(ok) + "\n", ["yes", "main"]
def one(seed):
    p, lab, skip = (temp if KIND == "temp" else drop)(seed); f = f"{T}/{seed}"
    open(f + ".rs", "w").write(p); log, bad = [], None
    for o in [], ["-O"]:
        r = run(["rustc", "+1.101.0", *o, "--edition=2024", "-Awarnings", f + ".rs", "-o", f + ".r"], t=100)
        if r[0]: return seed, "rustc refuses", r[2][:200], []
        out = 0
        while True:
            open(f + ".lab", "w").write(lab)
            c = run([D, "-j1", *o, "--edition", "2024", f + ".rs", "-o", f + ".n"], {"SLICE": f + ".lab", "SLICE_NOT": ",".join(skip), "VERIFY": "1"}, 100)
            w = re.search(r"^SLICE world: (.*)$", c[2], re.M); n = w and re.search(r"line (\d+)|(\d+):", w[1])
            if not n or out > 60: break
            ls = lab.split("\n"); ls[int(n[1] or n[2]) - 1] = ""; lab = "\n".join(ls); out += 1
        if not o: log = [l for l in c[2].splitlines() if l.startswith("SLICE")] + ([f"SLICE world lost {w[1]}"] if w else []) + ["SLICE left out"] * out
        if c[0]: bad = bad or ("build", str(o) + c[2][-500:]); continue
        a, b = run([f + ".r"]), run([f + ".n"])
        if "timeout" in (a[0], b[0]):
            k = min(len(a[1]), len(b[1])); same = a[0] == b[0] and a[1][:k] == b[1][:k]
        else: same = a[:2] == b[:2]
        if not same and not bad:
            k = next((k for k, (x, y) in enumerate(zip(a[1], b[1])) if x != y), 0); line = a[1][:k].count(b"\n")
            at = a[1][:k].rfind(b"|\n"); nth = a[1][at + 2 if at >= 0 else 0:k].count(b"\n")
            if KIND == "temp": name = (re.findall(rb"^(f\d+):", a[1][:k + 1], re.M) or [b"f?"])[-1].decode()
            else: name = (re.findall(r"\b(f\d+)\(", p[p.index("fn run()" if KIND == "unwind" else "fn main()"):]) + ["f?"] * 99)[nth]
            i = p.find(f"fn {name}("); who = p[i:p.find("\n" if KIND == "temp" else "\n}", i)]
            bad = "differs", f"{o} exits {a[0]} {b[0]} at {k}: {a[1][max(0, k - 50):k + 40]!r} {b[1][max(0, k - 50):k + 40]!r} \n{who[:3000]}"
    if not bad:
        for x in "rs", "lab", "r", "n": os.path.exists(f"{f}.{x}") and os.remove(f"{f}.{x}")
    return seed, *(bad or ("same", "")), log
KNOWN = [r"&\*&", r"'a: \{"]
C, M, took, old = collections.Counter(), collections.Counter(), 0, 0
with ThreadPoolExecutor(int(os.environ.get("CORES", 4))) as pool:
    for seed, what, say, log in pool.map(one, range(S, S + N)):
        if KIND == "temp" and what == "differs" and any(re.search(k, say.split("\n")[-1]) for k in KNOWN): what = "known fault of the lab's reader"
        C[what] += 1; took += sum(l.startswith("SLICE took") for l in log); old += sum("missing" in l for l in log)
        for l in log:
            if "missing" in l: M[re.sub(r"\d+", "N", l.split(": ", 1)[1])[:90]] += 1
            elif "world" in l or "left out" in l or "changed" in l: M[l[:140]] += 1
        if what not in ("same", "rustc refuses"): print("  ", seed, what, say)
print(dict(C)); print(M.most_common(25))
print("most memory in MB, output in MB, by whom:", MOST)
wrong = C["differs"] + C["build"]; least = int(os.environ.get("LEAST", 0))
print(f"RESULT {KIND} programs {N} wrong {wrong} bodies new {took} old {old} least {least}"); sys.exit(wrong > 0 or took < least or not C["same"])

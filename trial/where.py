#!/usr/bin/env python3
"""Where the instructions of the processor go, by crate and file, today and with the new core. On simbox, with $DERUST:
    where.py CRATE..
One thread, a new process each time. `M`: millions of instructions, the profile's share of what `perf stat` counts. WORST=60 prints that many functions.
EVENT=page-faults:10 or cache-misses:u:5003 counts something else, one sample for so many."""
import collections, os, re, subprocess, sys, tempfile
H = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [H, H + "/../tools"]; import real
def home(name):
    """The crate and module of a mangled name, and the name itself in short."""
    d = re.sub(r"\[[0-9a-f]+\]", "", name); path = re.search(r"\b(derust_\w+|derust|alloc|core|std|hashbrown|rustc_hash)::(\w+)", d)
    # `<derust::fx::Fx>::elab` stands in the module of the type; of a generic of another crate, whoever it is made for does not show.
    m = re.search(r"derust(_\w+)?::[\w:]+", d) if not d.startswith(("<hashbrown", "<alloc", "hashbrown", "alloc")) else path
    if not m: return "kernel, allocator, library", d
    p = m[0].split("::"); return ("::".join(p[: 3 if p[0] == "derust" and p[1] in ("fx", "lex") else 2]) if p[0].startswith("derust") else "library of Rust"), d
EVENT, _, EACH = os.environ.get("EVENT", "instructions:u:50021").rpartition(":")
def main():
    t = tempfile.mkdtemp(prefix="where"); worst = int(os.environ.get("WORST", "45")); total = collections.defaultdict(lambda: [0.0, 0.0]); fns = collections.defaultdict(lambda: [0.0, 0.0]); all_ = [0.0, 0.0]; stat = collections.defaultdict(lambda: [0, 0])
    try:
        for n in sys.argv[1:]:
            c = real.Crate(t, n); bad = c.expand()
            if bad: print(n, bad); continue
            open(f"{t}/refused", "w").close(); c.compile("old"); c.compile("core", core={"CORE_REFUSED": f"{t}/refused"}); c.compile("old")
            for k, new in enumerate(({}, {"DERUST_CORE": "1", "CORE_SKIP": f"{t}/refused"})):
                w = [real.D, *c.words, *c.externs("old"), "--crate-type=lib", "-C", "borrowck=no", "-o", f"{t}/none.rlib", c.text, "-j", "1"]; e = {**os.environ, **c.env, **new}
                s = subprocess.run(["perf", "stat", "-x,", "-e", "instructions:u,cycles:u,instructions:k,cycles:k,page-faults" + ("" if EVENT in "instructions:u cycles:u page-faults" else "," + EVENT), *w], env=e, capture_output=True, text=True).stderr
                counted = {x[2]: int(x[1]) for x in re.finditer(r"^(\d+),,([\w:-]+)", s, re.M)}
                for x, v in counted.items(): stat[x][k] += v
                m = counted[EVENT] / (1 if "fault" in EVENT else 1e6); all_[k] += m
                subprocess.run(["perf", "record", "-q", "-c", EACH, "-e", EVENT, "-o", f"{t}/perf", *w], env=e, capture_output=True)
                r = subprocess.run(["perf", "report", "-i", f"{t}/perf", "--stdio", "-q", "-F", "overhead,sym"], capture_output=True, text=True).stdout
                rows = [(float(x[1]) / 100 * m, x[2].strip()) for x in re.finditer(r"^\s*([\d.]+)%\s+\[.\] (.*)", r, re.M)]; names = demangled([x[1] for x in rows])
                for v, name in rows: h, d = home(names[name]); total[h][k] += v; fns[d][k] += v
        for x, (a, b) in stat.items(): print(f"{x:16} today {a:13}  new {b:13}  x {b / a:.3f}")
        print(f"{EVENT}, single ones or M: today {all_[0]:.0f}, new {all_[1]:.0f}, x {all_[1] / all_[0]:.3f}\n{'':44} today     new    more")
        for h, (a, b) in sorted(total.items(), key=lambda x: x[1][0] - x[1][1]):
            if max(a, b) > 0.002 * all_[0]: print(f"{h:42} {a:7.1f} {b:7.1f} {b - a:+7.1f}")
        print("\nfunctions that take more")
        for d, (a, b) in sorted(fns.items(), key=lambda x: x[1][0] - x[1][1])[:worst]: print(f"{a:7.1f} {b:7.1f} {b - a:+7.1f}  {d[:150]}")
    finally: subprocess.run(["rm", "-rf", t])
def demangled(names):
    """By the tool of binutils, which knows Rust's own mangling; without the arguments of generics."""
    said = subprocess.run(["c++filt", "-s", "rust"], input="\n".join(names), capture_output=True, text=True, check=True).stdout.splitlines()
    assert len(said) == len(names)
    def short(d):
        while (e := re.sub(r"::<[^<>]*>", "", d)) != d: d = e
        return d
    return dict(zip(names, map(short, said)))
main()

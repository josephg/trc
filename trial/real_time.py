#!/usr/bin/env python3
"""What whole crates cost: today's compiler and the same one with DERUST_CORE=1, by turns, each time in a new process. On simbox, with $DERUST:
    real_time.py ROUNDS CRATE..       CORE_GROUP=n: so many bodies are checked before they are lowered
The text is expanded by rustc. Both make a library with instructions, without the borrow checker, lints capped. Before that each is compiled
once with VERIFY and the bodies are counted; what the new core does not take goes to today's reader at once in the runs that are measured."""
import collections, os, re, statistics, subprocess, sys, tempfile
H = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [H, H + "/../tools"]; import real, comparerun as c
THREADS = [int(x) for x in os.environ.get("THREADS", "1").split(",")]
def call(crate, how, jobs, core, more=()):
    w = [*crate.words, *crate.externs(how), "--crate-type=lib", "-C", "borrowck=no", "-o", f"{crate.t}/none.rlib", crate.text, "--time", "-j", str(jobs), *more]
    e = {**os.environ, **crate.env, **({"DERUST_CORE": "1", "CORE_SKIP": f"{crate.t}/refused"} if core else {}), **({"CORE_SUM": "1", "CORE_TIME": "1"} if core == "sum" else {})}
    r = c.measured(["taskset", "-c", c.CORES[jobs], real.D, *w], None, e); phases = dict(re.findall(r"(\w+) ([\d.]+)", r["said"].splitlines()[-1].split("| ")[0]))
    return {"M": r["M"], "ms": r["ms"], "cpu ms": r["cpu ms"], **{k: float(v) for k, v in phases.items()}}, r["said"]
def main():
    rounds = int(sys.argv[1]); names = sys.argv[2:]; t = tempfile.mkdtemp(prefix="realtime"); os.makedirs(c.WORK); total = collections.defaultdict(lambda: [0, 0]); sums = collections.defaultdict(collections.Counter)
    try:
        for n in names:
            crate = real.Crate(t, n); bad = crate.expand()
            if bad: print(n, bad); continue
            open(f"{t}/refused", "w").close(); crate.compile("old"); first = crate.compile("core", core={"CORE_REFUSED": f"{t}/refused"}); took, why, _ = real.bodies(first[2])
            if first[0] or not took: print(f"{n} does not compile: {first[2][-3000:]}"); continue
            crate.compile("old"); print(f"== {n}: {took} bodies new, {sum(why.values())} refused, which today's reader takes at once")
            for j in THREADS:
                got = {False: collections.defaultdict(list), True: collections.defaultdict(list)}; call(crate, "old", j, False); call(crate, "old", j, True)
                for i in range(rounds):
                    for core in (False, True) if i % 2 else (True, False):
                        for k, v in call(crate, "old", j, core)[0].items(): got[core][k].append(v)
                a, b = [{k: statistics.median(v) for k, v in got[x].items()} for x in (False, True)]
                for k in ("door", "bodies", "total", "ms", "cpu ms", "M"):
                    if k not in a and k in b: print(f"   -j{j} {k:8} new {b[k]:9.2f}"); sums[j]["the phase " + k] += b[k]
                    if k in a: total[j, k][0] += a[k]; total[j, k][1] += b[k]; low = min(got[False][k]), min(got[True][k]); print(f"   -j{j} {k:8} today {a[k]:9.2f}  new {b[k]:9.2f}  x {b[k] / a[k]:.3f}   (least of {rounds}: {low[0]:.2f} {low[1]:.2f})", flush=True)
                if j == 1:
                    os.environ["SLICE_ASKED"] = "1"; said = call(crate, "old", j, True)[1]; del os.environ["SLICE_ASKED"]; tally = collections.Counter()
                    for l in re.findall(r"^ASKED (.*)", said, re.M):
                        for x, v in enumerate(l.split()): tally[x] += int(v)
                    print("   -j1 core/lower asks: " + ", ".join(f"{w} {tally[2 * i]} in {tally[2 * i + 1] / 1e6:.2f} ms" for i, w in enumerate(["terms", "types", "fields and variants", "fns", "others", "layouts by themselves"])))
                if j == 1 and n in os.environ.get("PERF", "").split(","):
                    for core in False, True:
                        w = [*crate.words, *crate.externs("old"), "--crate-type=lib", "-C", "borrowck=no", "-o", f"{t}/none.rlib", crate.text, "-j", "1"]; e = {**os.environ, **crate.env, **({"DERUST_CORE": "1", "CORE_SKIP": f"{t}/refused"} if core else {})}
                        subprocess.run(["perf", "record", "-q", "-F", "20000", "-e", "cycles:u", "-o", f"{t}/perf", real.D, *w], env=e, capture_output=True)
                        r = subprocess.run(["perf", "report", "-i", f"{t}/perf", "--stdio", "-q", "--percent-limit", "0.35", "-F", "overhead,sym"], capture_output=True, text=True); print(f"   PROFILE {n} {'new' if core else 'today'}\n" + "\n".join(l[:130] for l in r.stdout.splitlines() if l.strip())[:9000] + r.stderr[:300])
                os.environ["CORE_SUM"] = "1"; l = [re.search(r"reading in all ([\d.]+) ms, bodies read (\d+)", call(crate, "old", j, False)[1]) for _ in range(5)]; del os.environ["CORE_SUM"]
                m = statistics.median(float(x[1]) for x in l); print(f"   -j{j} today's reader by itself, summed over threads: {m:.2f} ms for {l[0][2]} bodies"); sums[j]["today reading"] += m; sums[j]["today bodies read"] += int(l[0][2])
                parts = collections.defaultdict(list); order = []
                for _ in range(5):
                    for l in call(crate, "old", j, "sum")[1].splitlines():
                        if not l.startswith("CORE"): continue
                        for k, v in re.findall(r"([a-z][a-z, ]*?) ([\d.]+)(?: ms|,|$)", l.partition(" ")[2] if l.startswith("CORESUM") else l[4:].strip()): parts[k].append(float(v)); order += [k] if k not in order else []
                m = {k: statistics.median(parts[k]) for k in order}; print(f"   -j{j} parts, summed over threads: " + ", ".join(f"{k} {v:g}" for k, v in m.items()))
                for k, v in m.items(): sums[j][k] += v
        for (j, k), (a, b) in total.items(): print(f"all -j{j} {k:8} today {a:9.2f}  new {b:9.2f}  x {b / a:.3f}")
        for j in sums: print(f"all -j{j} parts: " + ", ".join(f"{k} {v:.1f}" for k, v in sums[j].items()))
    finally: subprocess.run(["rm", "-rf", t, c.WORK])
main()

#!/bin/bash
# TRIAL 0h, on leaf: each step of the processor for one body, counted by our own functions. steps.sh CRATE NAME
cd "$(dirname "$0")/../.." || exit 1
export RUSTFLAGS="-Ctarget-cpu=znver3 -Awarnings"
cargo build --release -q -p derust-lower-bench --target-dir target/lower || exit 1
B=target/lower/release/derust-lower-bench; T=$(mktemp -d)
cat > $T/step.py <<'P'
import gdb, re
gdb.execute("set pagination off"); gdb.execute("set disable-randomization on"); gdb.execute("break derust_lower_bench::begin"); gdb.execute("run", to_string=True)
e = gdb.Breakpoint("derust_lower_bench::end"); end = int(re.search(r"0x\w+", gdb.execute("info breakpoints", to_string=True).splitlines()[-1])[0], 16); e.enabled = False; out = open("TRACE", "w"); gdb.execute("finish", to_string=True); t = gdb.selected_inferior()
gdb.execute("set scheduler-locking on")
for _ in range(400000):
    pc = gdb.newest_frame().pc()
    if abs(pc - end) < 8: break
    out.write(hex(pc) + "\n"); gdb.execute("stepi", to_string=True)
out.close(); base = min(int(m, 16) for m in re.findall(r"0x(\w+) .*derust-lower-bench", gdb.execute("info proc mappings", to_string=True))); print("BASE", hex(base)); gdb.execute("kill")
P
sed -i "s#TRACE#$T/trace#" $T/step.py
gdb -nx -batch -x $T/step.py --args $B /scratch/derust/joined/out $1 one "$2" 2>&1 | grep -E "^BASE|^ONE|^Python|^Error" | tee $T/said
python3 - $T/trace $B $(grep BASE $T/said | cut -d" " -f2) <<'P'
import collections, re, subprocess, sys
c = collections.Counter(open(sys.argv[1]).read().split()); base = int(sys.argv[3], 16); n = sum(c.values()); print("steps", n)
out = subprocess.run(["addr2line", "-aifC", "-e", sys.argv[2]], input="\n".join(hex(int(p, 16) - base) for p in c), capture_output=True, text=True).stdout.split("\n")
all, now = [], None
for l in out:
    if l.startswith("0x"): now = []; all.append(now)
    elif now is not None and l: now.append(l)
fn, line, outer = collections.Counter(), collections.Counter(), collections.Counter()
def short(f): 
    while (g := re.sub(r"<[^<>]*>", "", f)) != f: f = g
    return f.split("::")[-1]
for p, f in zip(c, all):
    pairs = list(zip(f[::2], f[1::2])); own = next(((a, b) for a, b in pairs if "/lower/src/" in b or "layouts.rs" in b), pairs[0])
    file = own[1].rsplit("/", 1)[-1].split(" ")[0]; fn[file.split(":")[0] + " " + short(own[0])] += c[p]; line[file] += c[p]; outer[short(pairs[-1][0])] += c[p]
for t, x in ("own fns", fn), ("as compiled", outer), ("lines", line): print(t, "; ".join(f"{a} {k}" for a, k in x.most_common(60)))
P
rm -r $T

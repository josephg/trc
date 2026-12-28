#!/bin/bash
# TRIAL 0h, on leaf: what core/lower costs for the real bodies, in instructions and time, beside the reader. price.sh [CRATE..]
cd "$(dirname "$0")/../.." || exit 1
export RUSTFLAGS="-Ctarget-cpu=znver3 -Awarnings"
cargo build --release -q -p derust-lower-bench --target-dir target/lower || exit 1
B=target/lower/release/derust-lower-bench; D=${DATA:-/scratch/derust/joined/out}; O=target/lower/price; mkdir -p $O; rm -f $O/*
ALL="bstr@1.12.1 hashbrown@0.17.2 serde_json@1.0.157 itertools@0.15.0 time@0.3.55 rayon@1.12.0 clap_builder@4.6.7 serde_core@1.0.230 regex_automata@0.4.19 syn@3.0.12 tokio@1.54.1"
count() { perf stat -x, -e instructions:u $B $D $1 count $2 $3 2>&1 >/dev/null | grep instructions | cut -d, -f1; }
for c in ${@:-$ALL}; do
    { $B $D $c shape; echo "COUNT $c $(count $c 1 0) $(count $c 2 0) $(count $c 4 0) $(count $c 1 1) $(count $c 1 2) $(count $c 1 6)"; } > $O/$c &
done; wait
# Times one after the other.
[ -n "$NO_TIME" ] || for c in ${@:-$ALL}; do taskset -c 2 $B $D $c time 7 >> $O/$c; done
cat $O/*
python3 - $O <<'P'
import glob, re, sys, collections
rows = []
for f in sorted(glob.glob(sys.argv[1] + "/*")):
    t = open(f).read(); n, done = map(int, re.search(r"bodies (\d+) lowered (\d+)", t).groups()); c = list(map(int, re.search(r"COUNT \S+ (.*)", t)[1].split()))
    m = re.search(r"read (\d+) first (\d+) again (\d+)", t); times = list(map(int, m.groups())) if m else [0, 0, 0]
    rows.append((f.rsplit("/", 1)[1], n, done, (c[2] - c[1]) / 2 / n, (c[3] - c[0]) / done, (c[5] - c[4]) / 4 / done, *times))
print(f"{'crate':22} bodies lowered | instructions a body: read  first lowering  further | ns: read first further")
for r in rows: print(f"{r[0]:22} {r[1]:6} {r[2]:6} | {r[3]:8.0f} {r[4]:8.0f} {r[5]:8.0f} | {r[6]:6} {r[7]:6} {r[8]:6}")
for name, out in ("all", ()), ("without tokio, serde_core", ("tokio", "serde_core")):
    l = [r for r in rows if r[0].split("@")[0] not in out]; n = sum(r[2] for r in l)
    print(f"{name:27} {n:6} |" + " ".join(f"{sum(r[i] * r[2] for r in l) / n:9.0f}" for i in range(3, 9)))
P

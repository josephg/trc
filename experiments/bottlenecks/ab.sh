#!/bin/bash
# ab.sh [-n RUNS] [-f k100,m1] BUILD.. : a BUILD is a '+'-joined feature list ("base" = unmodified fx.rs). M1 only.
# Builds each with `prof`, checks output against the plain build, then interleaves runs of the body pass.
cd "$(dirname "$0")/../.."; R=$PWD; B=/Users/seph/src/derust/target/bench; T=$(mktemp -d); N=9; FS=k100,m1
while [[ $1 == -* ]]; do [[ $1 == -n ]] && N=$2; [[ $1 == -f ]] && FS=$2; shift 2; done
for b in base "$@"; do [[ $b == pgo-* ]] && continue; f=prof; [[ $b == base ]] || f=prof,${b//+/,}
  cargo build --release --features $f --manifest-path core/Cargo.toml --target-dir target/ab-$b 2>&1 | grep -E "^error" -A9 && exit 1; done
for f in k10 k100 m1; do target/ab-base/release/derust $B/$f.rs -o $T/ref -j 1; for b in "$@"; do target/ab-$b/release/derust $B/$f.rs -o $T/o -j 1; cmp $T/ref $T/o || exit 1; done; done; echo "output identical: $*   load $(uptime | sed 's/.*averages: //')"
for f in ${FS//,/ }; do case $f in k100) t=0.556456;; m1) t=5.483090;; k10) t=0.057;; esac
  for r in $(seq $N); do for b in base "$@"; do PROF=1 target/ab-$b/release/derust $B/$f.rs -o $T/o -j 1 2>&1 | awk -v b=$b '/^EV bodies/{print b,($6+$7)/1e6,($8+$9)/1e6,$12/1e6}'; done; done > $T/r
  python3 -I - $T/r $t $f <<'P'
import sys,statistics as st
D={}
for l in open(sys.argv[1]):
    b,i,c,e=l.split(); D.setdefault(b,[]).append((float(i),float(c),float(e)))
t=float(sys.argv[2]); b0=None
for b,v in D.items():
    i=st.median(x[0] for x in v)/t; c=sorted(x[1]/t for x in v); m=st.median(c); b0=b0 or (i,c[0],m)
    print(f"{sys.argv[3]:5} {b:24} ins {i:7.1f} ({100*i/b0[0]-100:+5.1f}%)  cycles min {c[0]:6.1f} ({100*c[0]/b0[1]-100:+5.1f}%) med {m:6.1f} ({100*m/b0[2]-100:+5.1f}%)  runs {len(v)} E-core ms {max(x[2] for x in v):.1f}")
P
done; rm -rf $T
for b in base "$@"; do nm -n target/ab-$b/release/derust | python3 -I experiments/bottlenecks/codesize.py $b; done

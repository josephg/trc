#!/bin/bash
# On leaf, in a clone of this branch: builds the design variants and PGO builds (trained on tests/), checks output, and
# prints whole-process user-mode counters per token for each, pinned to one core under the shared lock.
cd "$(dirname "$0")/../../.."; B=~/src/derust/target/bench; T=$PWD/target; O=$T/o; mkdir -p $T
# RUSTFLAGS replaces the flags in core/.cargo/config.toml, so repeat them.
export RUSTFLAGS="-Ctarget-cpu=native"
PD=$(ls -d ~/.rustup/toolchains/nightly-x86_64-unknown-linux-gnu/lib/rustlib/*/bin/llvm-profdata); N=${N:-9}
build() { cargo build --release --manifest-path core/Cargo.toml --target-dir $T/ab-$1 --features "$2" 2>&1 | grep -E "^error" -A9; }
build base ""; build regval regval; build flat+regval flat,regval; build cold cold; build all flat,regval,cold; V="base regval flat+regval cold all"
for v in base:"" all:flat,regval,cold,free; do n=${v%%:*} f=${v#*:}; rm -rf $T/raw-$n
  RUSTFLAGS="${RUSTFLAGS} -Cprofile-generate=$T/raw-$n" build gen-$n "$f"
  for i in tests/run/*.rs tests/panic/*.rs tests/run_generics/*.rs; do LLVM_PROFILE_FILE=$T/raw-$n/%p.profraw $T/ab-gen-$n/release/derust $i -o $O -j 1 >/dev/null 2>&1; done
  $PD merge -o $T/$n.profdata $T/raw-$n; RUSTFLAGS="${RUSTFLAGS} -Cprofile-use=$T/$n.profdata" build pgo-$n "$f"; V="$V pgo-$n"; done
for f in k100 m1; do case $f in k100) t=727839;; m1) t=7245057;; esac
  for v in $V; do $T/ab-$v/release/derust $B/$f.rs -o $O.$v -j 1 >/dev/null || exit 1; cmp $O.base $O.$v || exit 1; done; echo "$f identical, load $(cut -d' ' -f1 /proc/loadavg)"
  flock ~/src/derust/target/bench.lock bash -c 'for r in $(seq '$N'); do for v in '"$V"'; do
    taskset -c 4 perf stat -x, -e instructions:u,cycles:u,branch-misses:u,ic_tag_hit_miss.instruction_cache_miss:u,duration_time -o '$O'.p '$T'/ab-$v/release/derust '$B/$f'.rs -o '$O' -j 1 --time 2>&1 | grep -o "bodies [0-9.]*" | sed "s/^/$v /"
    grep , '$O'.p | cut -d, -f1,3,5 | sed "s/^/$v,/"; done; done' > $O.r
  python3 -I - $O.r $t <<'P'
import sys,statistics as st
D={};t=float(sys.argv[2]);pct=[]
for l in open(sys.argv[1]):
    l=l.strip()
    if ' bodies ' in l: v,_,x=l.split(); D.setdefault(v,{}).setdefault('bodies ms',[]).append(float(x)); continue
    v,x,e,p=(l.split(',')+['']*4)[:4]
    if not x: continue
    x=float(x); e=e.split(':')[0]
    if 'duration' in e: D.setdefault(v,{}).setdefault('total ms',[]).append(x/1e6)
    else: D.setdefault(v,{}).setdefault(e.split('.')[-1],[]).append(x/t)
b=D['base']
for v,d in D.items(): print(f"{v:16}"+'  '.join(f"{k[:14]} {st.median(x):7.2f} ({100*st.median(x)/st.median(b[k])-100:+5.1f}%)" for k,x in d.items()), 'n',len(d['total ms']))
P
done
for v in $V; do nm -n $T/ab-$v/release/derust | python3 -I experiments/bottlenecks/codesize.py $v; done

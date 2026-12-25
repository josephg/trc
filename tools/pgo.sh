#!/bin/bash
# tools/pgo.sh [OPTIONS] : profile-guided release build. Builds an instrumented compiler, trains it on fixed programs and builds
# again with the merged profile, in about 15 s (leaf) or 25 s (M1). Result: target/pgo/core/derust-pgo.
#   --release         for shipping: link-time optimisation in the final build too (no faster so far, but 3 s slower to build), and
#                     check that the result compiles every training program to the same bytes as the instrumented compiler
#   --src DIR         tree to build (default: this one); the training programs always come from the tree this script is in
#   --out DIR         working directory and home of the result (default: SRC/target/pgo/CRATE)
#   --crate baseline  build the control compiler instead of core
#   --skip A,B,..     leave these training programs out. A program that is rejected, crashes or takes over 10 s fails the build; all
#                     rejected ones are listed, also in OUT/rejects. Builds that are to be compared need the same set, so skip them
#                     in every one of these builds (tools/leaf.sh does).
#   --targets A,B,..  train compiling for each of these targets (default: only for the compiler's own default)
#   --list            print the training set and exit
#   --seed N          first minigen seed (default 9000); only for measuring how much the choice of programs matters
#   --recipe-id       print a hash of the recipe, its programs and the toolchain, for use as a cache key, and exit
# LLVM_PROFDATA overrides the search for an llvm-profdata of rustc's LLVM version.
export RUSTC_BOOTSTRAP=1 # some of our tests need a feature
export DERUST_SHIP=1 # the result does not know where it was built, as that goes away: see core/build.rs
set -euo pipefail
die() { echo "pgo.sh: $*" >&2; exit 1; }
trap 'echo "pgo.sh: failed at line $LINENO, no binary was produced" >&2' ERR
R=$(cd "$(dirname "$0")/.." && pwd) src= out= crate=core skip= list= release= seed=9000 id= tlist=default
while [ $# -gt 0 ]; do case $1 in --src) src=$2; shift;; --out) out=$2; shift;; --crate) crate=$2; shift;; --seed) seed=$2; shift;; --targets) tlist=$2; shift;;
  --skip) skip=$2; shift;; --list) list=1;; --release) release=1;; --recipe-id) id=1;; *) sed -n 2,16p "$0"; exit 2;; esac; shift; done

# --- The recipe. Never train on what the benchmarks measure: k10, k100, m1 and gen-s1..s3 (seeds 1-3) stay out. ---
TESTS="run panic run_generics run_traits run_closures run_drop run_macros run_privacy run_files" # directories in tests/ whose programs all compile; one may be a directory with a main.rs
programs() { cat <<P
normal    --profile normal --lines 24000
huge_fn   --profile huge_fn --lines 6000
tiny_fns  --profile tiny_fns --lines 8000
types     --profile types --lines 8000
match     --profile wide_match --lines 6000
imports   --profile imports --lines 6000
module    --profile one_module --lines 8000
gen_k1    --profile generics --lines 6000 --instances 1
gen_k4    --profile generics --lines 6000 --instances 4
gen_hand  --profile generics --lines 3000 --instances 2 --handwritten
fuzz      --fuzz --lines 600
fuzz_p    --fuzz --panics --lines 600
tr1_k1    --profile traits --level 1 --lines 3000 --instances 1
tr1_k4    --profile traits --level 1 --lines 3000 --instances 4
tr2_k1    --profile traits --level 2 --lines 3000 --instances 1
tr2_k4    --profile traits --level 2 --lines 3000 --instances 4
real      --profile real --lines 6000
cl_k1     --profile closures --lines 3000 --instances 1 --seed 9100
cl_k4     --profile closures --lines 3000 --instances 4 --seed 9101
dr_k1     --profile drop --lines 3000 --instances 1 --seed 9200
dr_k4     --profile drop --lines 3000 --instances 4 --seed 9201
real_cd   --profile real --closures --drop --lines 6000 --seed 9202
ma_k1     --profile macros --lines 2000 --uses 1 --seed 9300
ma_k8     --profile macros --lines 3000 --uses 8 --seed 9301
real_m    --profile real --closures --drop --macros --lines 6000 --seed 9302
modern    --profile modern --with lib,async --lines 6000 --seed 9400
P
}                                        # one minigen program per line: name, options. Seeds are consecutive from --seed, unless given (closures with seed 9017 do not compile).
RUNS="1-O 1-g 1 4"                       # thread counts, one training run each; -O: with optimisations, -g: with lines, as cargo asks for
# ---

if [ -n "$id" ]; then cd "$R"; { cat tools/pgo.sh; for d in $TESTS; do find tests/$d -name '*.rs' | sort | xargs cat; done; cat tools/gen/Cargo.* tools/gen/src/*.rs tools/gen/src/modern/*; rustc -vV; } | git hash-object --stdin | cut -c1-8; exit; fi
names=() all=" " # tests as directory/name, minigen programs as minigen/name
for d in $TESTS; do n=0; for f in "$R"/tests/$d/*.rs "$R"/tests/$d/*/main.rs; do [ -f "$f" ] || continue; f=${f#"$R"/tests/}; all="$all${f%.rs} "; n=1; done; [ $n = 1 ] || die "no programs in tests/$d"; done
while read -r n _; do all="${all}minigen/$n "; done < <(programs)
for n in ${skip//,/ }; do [ "${all/ $n / }" != "$all" ] || die "--skip: no training program $n"; done
for n in $all; do case ",$skip," in *",$n,"*) ;; *) names+=("$n");; esac; done
if [ -n "$list" ]; then echo "${#names[@]} programs: ${names[*]}"; exit; fi
src=$(cd "${src:-$R}" && pwd); [ -f "$src/$crate/Cargo.toml" ] || die "no crate $src/$crate"
out=${out:-$src/target/pgo/$crate}; mkdir -p "$out"; out=$(cd "$out" && pwd)
case $crate in core) name=derust;; baseline) name=minibase RUNS=none;; *) die "unknown crate $crate";; esac
# What only the build needs, several GB, goes when it ends, also if it failed; the logs and the result stay.
clean() {
  local d
  for d in raw exe in cfg instr use std; do rm -rf "${out:?}/$d"; done
  rm -f "${out:?}/serial.txt" "${out:?}/par.txt" "${out:?}/merged.txt"
}
trap clean EXIT
rm -f "$out/$name-pgo" "$out/rejects"; clean; mkdir -p "$out/raw" "$out/exe"
# RUSTFLAGS in the environment would replace the flags of .cargo/config.toml (target-cpu, and with it the AVX-512 lexer).
# Flags given with --config are added to them instead.
host=$(rustc -vV | sed -n 's/^host: //p') llvm=$(rustc -vV | sed -n 's/^LLVM version: //p')
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS CARGO_BUILD_TARGET "CARGO_TARGET_$(echo "$host" | tr a-z- A-Z_)_RUSTFLAGS"

matches() { "$1" --version 2>/dev/null | grep -qE "LLVM version ${llvm//./\\.}([^0-9]|$)"; }
pd=
if [ -n "${LLVM_PROFDATA:-}" ]; then matches "$LLVM_PROFDATA" || die "$LLVM_PROFDATA is not from LLVM $llvm"; pd=$LLVM_PROFDATA; else
  for p in "$(rustc --print sysroot)/lib/rustlib/$host/bin/llvm-profdata" ~/.rustup/toolchains/*/lib/rustlib/"$host"/bin/llvm-profdata; do
    if [ -x "$p" ] && matches "$p"; then pd=$p; break; fi; done; fi
[ -n "$pd" ] || die "no llvm-profdata for LLVM $llvm (rustup component llvm-tools, or set LLVM_PROFDATA)"

# lap NAME: adds the time since the last lap to NAME in the report.
now() { perl -MTime::HiRes=time -e 'printf "%d", 1000 * time'; }
t0=$(now) laps=; lap() { local t; t=$(now); laps="$laps  $1 $(((t - t0) / 1000)).$(((t - t0) % 1000 / 100))"; t0=$t; }
limited() { perl -e 'alarm 10; exec @ARGV or exit 127' "$@"; } # macOS has no timeout(1)
flags() { local s= f; for f in "$@"; do s="$s${s:+,}\"$f\""; done; echo "target.$host.rustflags=[$s]"; }
# The configuration cargo really passes, as rustc sees it, must not differ from a plain build's.
cfg() { (cd "$src/$crate" && cargo rustc --release --offline -q --target-dir "$out/cfg" "$@" -- --print cfg) | sort; }
stage() { # DIR FLAG.. : builds the crate with extra flags
  local d=$1 log=$out/$1.log; shift
  [ "$(cfg)" = "$(cfg --config "$(flags "$@")")" ] || die "$d: the extra flags change the target configuration"
  (cd "$src/$crate" && cargo build --release --offline -v --config "$(flags "$@")" --target-dir "$out/$d") > "$log" 2>&1 || { grep -E '^error' -A9 "$log" >&2 || tail -20 "$log" >&2; die "$d build failed"; }
  grep -qF -- "$1" "$log" || grep -qE "Fresh $name " "$log" || die "$d: cargo did not pass $1"
}

# The generator is cheap to keep: cargo rebuilds it when its sources change.
(cargo build --release --offline --manifest-path "$R/tools/gen/Cargo.toml" --target-dir "$R/tools/gen/target" > "$out/gen.log" 2>&1) & gen=$!
# Exact counters whatever the threads do; no value profiles, which depend on the order of events.
# No link-time optimisation or debug info: instrumentation happens before, so the profile is the same. They must be set with these
# flags: cargo's profile settings are part of the symbol names, and with other names the profile would not apply.
stage instr "-Cprofile-generate=$out/raw" -Cllvm-args=-instrprof-atomic-counter-update-all -Cllvm-args=-disable-vp=true -Cdebuginfo=0 -Clto=off
lap instr; wait $gen || { cat "$out/gen.log" >&2; die "minigen build failed"; }; lap minigen
mkdir -p "$out/in"; rm -f "$out"/in/*.rs
while read -r n opts; do
  limited "$R/tools/gen/target/release/minigen" --seed $seed $opts -o "$out/in/$n.rs" > "$out/gen.log" 2>&1 || { cat "$out/gen.log" >&2; die "minigen $opts failed"; }
  seed=$((seed + 1))
done < <(programs)
file() { case $1 in minigen/*) echo "$out/in/${1#*/}.rs";; *) echo "$R/tests/$1.rs";; esac; }

lap programs; raws=() par=() i=0; : > "$out/rejects.new"
# Old compilers do not know -O or -g (creep.sh still builds one).
echo 'fn main() {}' > "$out/in/none.rs"
for o in -O -g; do
  if ! LLVM_PROFILE_FILE=$out/exe/none.profraw limited "$out/instr/release/$name" "$out/in/none.rs" -o "$out/exe/none" $o > /dev/null 2>&1; then
    echo "pgo.sh: no $o here: not trained with it" >&2; RUNS=${RUNS/1$o /}
  fi
done
# With the real library, which old compilers have to be told. Its images are made here, before there is a limit of time, and are no part of the profile.
# Those from before it are trained with their own.
LIB=("--std" "real"); export DERUST_CACHE=$out/std
for o in "" -O; do for T in ${tlist//,/ }; do t=; [ "$T" = default ] || t="--target $T"
  LLVM_PROFILE_FILE=$out/exe/none.profraw "$out/instr/release/$name" "$out/in/none.rs" -o "$out/exe/none" "${LIB[@]}" $o $t > "$out/run.log" 2>&1 || { echo "pgo.sh: not trained with the real library: $(head -1 "$out/run.log" | cut -c1-200)" >&2; LIB=(); break 2; }; done; done
lap images
for n in "${names[@]}"; do
  f=$(file "$n") i=$((i + 1)) k=0
  for j in $RUNS; do for T in ${tlist//,/ }; do
    t="-j ${j%-*}"; case $j in *-*) t="$t -${j#*-}";; esac; [ "$T" = default ] || t="$t --target $T"; [ $crate = core ] || t= # baseline has no -j
    raw=$out/raw/$i.$k.profraw r=0
    LLVM_PROFILE_FILE=$raw limited "$out/instr/release/$name" "$f" -o "$out/exe/$i" $t ${LIB[@]+"${LIB[@]}"} > /dev/null 2> "$out/run.log" || r=$?
    case $r in 0) ;; 142) die "$n: the instrumented compiler took over 10 s ($t)";;
      1) if grep -q 'internal compiler error' "$out/run.log" || ! grep -q 'error: ' "$out/run.log"; then head -5 "$out/run.log" >&2; die "$n: the instrumented compiler failed ($t)"; fi
         echo "pgo.sh: $n is rejected: $(head -1 "$out/run.log")" >&2; echo "$n" >> "$out/rejects.new"; break;;
      *) head -5 "$out/run.log" >&2; die "$n: the instrumented compiler crashed with status $r ($t)";; esac
    [ -s "$raw" ] || die "$n: no profile was written ($t)"
    if [ "$j" != 4 ]; then raws+=("$raw"); else par+=("$raw"); fi; k=$((k + 1))
  done; done
done
if [ -s "$out/rejects.new" ]; then mv "$out/rejects.new" "$out/rejects"; die "programs were rejected; for all builds to be compared, use --skip $(paste -sd, "$out/rejects")"; fi

lap train
# Serial runs give the same counts every time, parallel runs do not, and the smallest difference changes the binary. So parallel
# runs contribute only the functions that no serial run enters, with counts rounded to a power of two
# and rare events (lost races) dropped.
"$pd" merge --text -o "$out/serial.txt" "${raws[@]}"; : > "$out/par.txt"
if [ ${#par[@]} != 0 ]; then "$pd" merge --text -o "$out/par.txt" "${par[@]}"; fi
python3 -I - "$out" <<'P'
import sys
def read(name): # name -> (lines before the counts, counts); a record is: name, hash, number of counters, counters
    d = {}
    for rec in open(f'{sys.argv[1]}/{name}.txt').read().split('\n\n'):
        l = [x for x in rec.split('\n') if x and x[0] not in '#:']
        if l: n = int(l[2]); d[l[0]] = (l[:3], [int(x) for x in l[3:3 + n]]); assert len(l) == 3 + n, l[0]
    return d
serial, par, added = read('serial'), read('par'), 0
with open(f'{sys.argv[1]}/merged.txt', 'w') as f:
    f.write(':ir\n')
    for k in sorted(serial | par):
        h, c = serial.get(k) or par[k]
        if not any(c) and k in par and any(par[k][1]): h, c = par[k]; c = [1 << (x * x // 2).bit_length() // 2 if x > 7 else 0 for x in c]; added += 1
        f.write('\n'.join(h + [str(x) for x in c]) + '\n\n')
print(f'pgo.sh: {added} functions run only with several threads')
P
"$pd" merge -o "$out/new.profdata" "$out/merged.txt"
prof=$out/$(git hash-object "$out/new.profdata" | cut -c1-16).profdata # a new name when the content changes, so that cargo sees it
mv "$out/new.profdata" "$prof"
nf=$("$pd" show "$prof" | sed -n 's/^Total functions: //p'); [ "${nf:-0}" -gt 100 ] || die "the merged profile covers only ${nf:-0} functions"
lap merge
opt=(); [ -n "$release" ] || opt=(-Clto=off)
# The compiler waits for instructions more than for anything else: this order of blocks makes for 8% fewer misses of the instruction cache and 2.5% less time (EXPERIMENTS.md, 42).
stage use "-Cprofile-use=$prof" -Cllvm-args=-disable-vp=true -Cllvm-args=-enable-ext-tsp-block-placement -Cllvm-args=-pgo-warn-missing-function ${opt[@]+"${opt[@]}"}
# LLVM reports a function whose profile is stale or missing. A few unexecuted ones that stage 1 inlined away are normal.
# The build script gets the same flags.
grep -E '^warning: .*(profil|hash mismatch|prof data)' "$out/use.log" | grep -v build_script > "$out/warn.log" || true
bad=$(grep -vc 'no profile data available .* up to 0 count discarded' "$out/warn.log" || true) none=$(($(wc -l < "$out/warn.log") - bad))
[ "$bad" = 0 ] && [ $none -lt $((nf / 50)) ] || { grep -v ' up to 0 count' "$out/warn.log" | head -5 >&2; die "stale profile: $bad functions do not match, $none of $nf are missing"; }
lap build; i=0
[ -z "$release" ] || for n in "${names[@]}"; do i=$((i + 1)) # the optimised compiler must produce what the instrumented one did
  limited "$out/use/release/$name" "$(file "$n")" -o "$out/exe/pgo" ${LIB[@]+"${LIB[@]}"} $([ $crate != core ] || echo -j 1) > /dev/null 2>&1 && cmp -s "$out/exe/pgo" "$out/exe/$i" || die "$n: the PGO binary fails or its output differs"; done
[ -z "$release" ] || lap verify; echo "seconds:$laps"
cp "$out/use/release/$name" "$out/$name-pgo.new"; mv "$out/$name-pgo.new" "$out/$name-pgo"
echo "built $out/$name-pgo (trained on ${#names[@]} programs${skip:+, without $skip}, $nf functions, profile $(basename "$prof" .profdata))"

#!/bin/bash
# tools/pgo.sh [OPTIONS] : profile-guided release build. Builds an instrumented compiler, trains it on fixed programs and builds
# again with the merged profile. Result: target/pgo/core/derust-pgo. `cargo build --release` stays the quick everyday build.
#   --src DIR         tree to build (default: this one); the training programs always come from the tree this script is in
#   --out DIR         working directory and home of the result (default: SRC/target/pgo/CRATE)
#   --crate baseline  build the control compiler instead of core
#   --allow-rejects   skip training programs the compiler rejects (older commits, baseline) instead of failing; lists them
#   --seed N          first minigen seed (default 9000); only for measuring how much the choice of programs matters
#   --recipe-id       print a hash of the recipe, its programs and the toolchain, for use as a cache key, and exit
# LLVM_PROFDATA overrides the search for an llvm-profdata of rustc's LLVM version.
set -euo pipefail
die() { echo "pgo.sh: $*" >&2; exit 1; }
trap 'echo "pgo.sh: failed at line $LINENO, no binary was produced" >&2' ERR
R=$(cd "$(dirname "$0")/.." && pwd) src= out= crate=core rejects= seed=9000 id=
while [ $# -gt 0 ]; do case $1 in --src) src=$2; shift;; --out) out=$2; shift;; --crate) crate=$2; shift;; --seed) seed=$2; shift;;
  --allow-rejects) rejects=1;; --recipe-id) id=1;; *) sed -n 2,10p "$0"; exit 2;; esac; shift; done

# --- The recipe. Never train on what the benchmarks measure: k10, k100, m1 and gen-s1..s3 (seeds 1-3) stay out. ---
TESTS="run panic run_generics"           # directories in tests/ whose programs all compile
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
P
}                                        # one minigen program per line: name, options. Seeds are consecutive from --seed.
RUNS="1 4 8"                             # thread counts, one training run each
# ---

if [ -n "$id" ]; then cd "$R"; { cat tools/pgo.sh; for d in $TESTS; do cat tests/$d/*.rs; done; cat tools/gen/Cargo.* tools/gen/src/*.rs; rustc -vV; } | git hash-object --stdin | cut -c1-8; exit; fi
src=$(cd "${src:-$R}" && pwd); [ -f "$src/$crate/Cargo.toml" ] || die "no crate $src/$crate"
out=${out:-$src/target/pgo/$crate}; mkdir -p "$out"; out=$(cd "$out" && pwd)
case $crate in core) name=derust;; baseline) name=minibase RUNS=none;; *) die "unknown crate $crate";; esac
rm -f "$out/$name-pgo"; rm -rf "$out/raw" "$out/exe"; mkdir -p "$out/raw" "$out/exe"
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

flags() { local s= f; for f in "$@"; do s="$s${s:+,}\"$f\""; done; echo "target.$host.rustflags=[$s]"; }
# The configuration cargo really passes, as rustc sees it, must not differ from a plain build's.
cfg() { (cd "$src/$crate" && cargo rustc --release --offline -q --target-dir "$out/cfg" "$@" -- --print cfg) | sort; }
stage() { # DIR FLAG.. : builds the crate with extra flags
  local d=$1 log=$out/$1.log; shift
  [ "$(cfg)" = "$(cfg --config "$(flags "$@")")" ] || die "$d: the extra flags change the target configuration"
  (cd "$src/$crate" && cargo build --release --offline -v --config "$(flags "$@")" --target-dir "$out/$d") > "$log" 2>&1 || { grep -E '^error' -A9 "$log" >&2 || tail -20 "$log" >&2; die "$d build failed"; }
  grep -qF -- "$1" "$log" || grep -qE "Fresh $name " "$log" || die "$d: cargo did not pass $1"
}

# Both the generator and the instrumented compiler are cheap to keep: cargo rebuilds them when their sources change.
(cargo build --release --offline --manifest-path "$R/tools/gen/Cargo.toml" --target-dir "$out/gen" > "$out/gen.log" 2>&1) & gen=$!
# Exact counters whatever the threads do; no value profiles, which depend on the order of events.
stage instr "-Cprofile-generate=$out/raw" -Cllvm-args=-instrprof-atomic-counter-update-all -Cllvm-args=-disable-vp=true
wait $gen || { cat "$out/gen.log" >&2; die "minigen build failed"; }

inputs=(); mkdir -p "$out/in"; rm -f "$out"/in/*.rs
for d in $TESTS; do for f in "$R"/tests/$d/*.rs; do [ -f "$f" ] || die "no programs in tests/$d"; inputs+=("$f"); done; done
while read -r n opts; do
  "$out/gen/release/minigen" $opts --seed $seed -o "$out/in/$n.rs" > "$out/gen.log" 2>&1 || { cat "$out/gen.log" >&2; die "minigen $opts failed"; }
  inputs+=("$out/in/$n.rs"); seed=$((seed + 1))
done < <(programs)

raws=() par=() used=() skipped=0 i=0
for f in "${inputs[@]}"; do
  i=$((i + 1)); mine=(); ok=1; r=0
  for j in $RUNS; do j="-j $j"; [ $crate = core ] || j= # baseline has no -j
    raw=$out/raw/$i.${#mine[@]}.profraw; mine+=("$raw")
    LLVM_PROFILE_FILE=$raw "$out/instr/release/$name" "$f" -o "$out/exe/$i" $j > /dev/null 2> "$out/run.log" || { ok=; break; }
    [ -s "$raw" ] || die "no profile was written for $f"
  done
  if [ -n "$ok" ]; then raws+=("${mine[0]}"); par+=("${mine[@]:1}"); used+=("$i:$f"); else
    [ -n "$rejects" ] || { head -5 "$out/run.log" >&2; die "the instrumented compiler failed on $f"; }
    skipped=$((skipped + 1)); rm -f "$out/exe/$i"; echo "pgo.sh: not trained on ${f##*/}: $(head -1 "$out/run.log")"; fi
done
[ ${#used[@]} -gt $skipped ] || die "$skipped of ${#inputs[@]} training programs were rejected"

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

stage use "-Cprofile-use=$prof" -Cllvm-args=-disable-vp=true -Cllvm-args=-pgo-warn-missing-function
# LLVM reports a function whose profile is stale or missing. A few unexecuted ones that stage 1 inlined away are normal.
grep -E '^warning: .*(profil|hash mismatch|prof data)' "$out/use.log" > "$out/warn.log" || true
bad=$(grep -vc 'no profile data available .* up to 0 count discarded' "$out/warn.log" || true) none=$(($(wc -l < "$out/warn.log") - bad))
[ "$bad" = 0 ] && [ $none -lt $((nf / 50)) ] || { grep -v ' up to 0 count' "$out/warn.log" | head -5 >&2; die "stale profile: $bad functions do not match, $none of $nf are missing"; }
for u in "${used[@]}"; do i=${u%%:*} # the optimised compiler must produce what the instrumented one did
  "$out/use/release/$name" "${u#*:}" -o "$out/exe/pgo" $([ $crate != core ] || echo -j 1) > /dev/null 2>&1 && cmp -s "$out/exe/pgo" "$out/exe/$i" || die "wrong output for ${u#*:}"; done
cp "$out/use/release/$name" "$out/$name-pgo.new"; mv "$out/$name-pgo.new" "$out/$name-pgo"
echo "built $out/$name-pgo (trained on ${#used[@]} programs, $skipped skipped, $nf functions, profile $(basename "$prof" .profdata))"

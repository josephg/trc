#!/bin/bash
# tests/crowds.sh COMPILER FILES.. : long lists of trait items and impls are looked up in another way (crowd.rs).
# With all lists looked up so, and with none, each program must come out the same.
export RUSTC_BOOTSTRAP=1 # some of the tests need a feature
ulimit -t 20
export cc=$1
shift
export d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT

# What the compiler says goes to a file of its own: warnings must not come between the lines that are counted.
one() {
  out=$d/$(tr / _ <<< "$1")
  edition=$(sed -n 's|^// edition: *\([0-9]*\).*|\1|p' "$1" | head -1)
  for least in 0 4000000000; do
    $cc "$1" ${edition:+--edition $edition} $(sed -n 's|^// flags: ||p' "$1") -o "$out.$least" -Z crowd-items=$least -Z crowd-impls=$least 2> "$out.said" || { echo "FAIL $1: from $least on: $(head -c 300 "$out.said" | tr '\n' ' ')"; rm -f "$out".*; return; }
  done
  cmp "$out.0" "$out.4000000000" && echo "ok $1"
  rm -f "$out".*
}
export -f one

printf '%s\n' "$@" | xargs -P "${JOBS:-4}" -I{} bash -c 'one {}' > "$d/all" 2>&1
grep -v '^ok' "$d/all"
n=$(grep -c '^ok' "$d/all")
echo "lists looked up in both ways: $n of $# ok"
[ "$n" = $# ]

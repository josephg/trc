#!/bin/bash
# tests/reproducible.sh COMPILER FILE.. : every program as a library with --reproducible, twice with one thread and once with eight. All three must be the same: a byte without a value
# (padding, the payload of a `None`) shows as another address of the process.
export RUSTC_BOOTSTRAP=1 # some of the tests need a feature
export D=$1 T=$(mktemp -d); shift; ulimit -t 20
one() { local t; t=$(mktemp -d "$T/XXXXXX"); for j in 1 1 8; do rm -f "$t/lib"; "$D" -j$j --crate-type lib --crate-name x --reproducible "$1" -o "$t/lib" 2>/dev/null || { echo none; break; }; shasum < "$t/lib"; done > "$t/sums"
  grep -q none "$t/sums" && echo "none $1" && return; [ $(sort -u "$t/sums" | wc -l) = 1 ] && echo "ok $1" || echo "DIFFERS $1"; rm -rf "$t"; }
export -f one
printf '%s\n' "$@" | xargs -P ${JOBS:-4} -I{} bash -c 'one {}' > "$T/all"; grep DIFFERS "$T/all"
n=$(grep -c '^ok' "$T/all"); echo "libraries made again: $n the same, $(grep -c '^none' "$T/all") do not compile as one"
# Some cannot be a library. If many more do not compile, this has not seen what it is for.
none=$(grep -c '^none' "$T/all"); [ $((none * 20)) -le $# ] || { echo "FAIL: too many do not compile:"; grep '^none' "$T/all" | head -20; }
! grep -q DIFFERS "$T/all"; r=$?; rm -rf "$T"; [ $((none * 20)) -le $# ] && [ $((n + none)) = $# ] && exit $r; exit 1

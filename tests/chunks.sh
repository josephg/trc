#!/bin/bash
# tests/chunks.sh COMPILER files.. : the output, or the error, must not depend on where the source is cut. Compiles each file whole and in chunks
# of a few bytes to some KB, as env CHUNK sets it (every `}` in column 0 can end one), with 1 and 8 threads.
# A test may be a directory with a main.rs.
export RUSTC_BOOTSTRAP=1 # some of the tests need a feature
ulimit -t 20; cc=$1; shift; export cc
one() { [ -d "$1" ] && set -- "$1/main.rs"; o=$(mktemp); ref=
  for c in 999999999 1 40 300 3000; do for j in 1 8; do : > $o; e=$(CHUNK=$c perl -e 'alarm 10; exec @ARGV' $cc "$1" -o $o -j $j 2>&1); r="$? $e $(shasum < $o)"
    [ -z "$ref" ] && ref=$r; case "$r" in 0*|1*) ;; *) echo "FAIL $1: CHUNK=$c -j $j: $r"; exit;; esac
    [ "$r" = "$ref" ] || { echo "FAIL $1: CHUNK=$c -j $j: $(head -c 300 <<<"$r")"; exit; }; done; done
  rm -f $o; echo "ok $1"; }
export -f one
printf '%s\n' "$@" | xargs -P ${JOBS:-4} -I{} bash -c 'one {}' | sort

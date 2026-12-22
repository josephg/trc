#!/bin/bash
# tests/reject.sh COMPILER files.. : each program must be rejected by rustc and, with an ordinary error, by COMPILER. It may be a directory with a main.rs.
ulimit -t 20; cc=$1; shift; export cc
one() { [ -d "$1" ] && set -- "$1/main.rs"; o=$(mktemp); unset RUSTC_BOOTSTRAP; grep -q "^#!\[feature" "$1" && export RUSTC_BOOTSTRAP=1; rustc --edition 2021 -A warnings --emit=obj "$1" -o $o 2>/dev/null && { echo "ORACLE-ACCEPTS $1"; exit; }
  for j in 1 8; do e=$(perl -e 'alarm 10; exec @ARGV' $cc "$1" -o $o -j $j 2>&1); r=$?
    case "$r $e" in "1 error: internal"*|"1 error: unsupported"*) echo "FAIL $1: $e"; exit;; "1 error: "*) ;; *) echo "FAIL $1: exit $r $e"; exit;; esac; done
  rm -f $o; echo "ok $1: $(head -1 <<<"$e")"; }
export -f one
printf '%s\n' "$@" | xargs -P ${JOBS:-4} -I{} bash -c 'one {}' | sort

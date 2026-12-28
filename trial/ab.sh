#!/bin/bash
# ab.sh CRATE..: two compilers of this branch, $A and $B, on the same crates in one job, by turns of three rounds: whole crates with the new core.
cd "$(dirname "$0")/.." || exit 1
for r in 1 2 3; do for v in A B; do DERUST=${!v} THREADS=${THREADS:-1} python3 trial/real_time.py ${ROUNDS:-5} "$@" | grep "^all" | cut -c1-420 | sed "s/^/$v$r /"; done; done
for v in A B; do echo "== $v"; DERUST=${!v} python3 trial/misses.py "$@"; done

#!/bin/bash
# insts.sh N A,B.. FILE.. : instructions at -j 1, minimum of N interleaved runs (macOS: /usr/bin/time -l; Linux: perf stat), and the change against A.
n=$1 IFS=, ; cs=($2); unset IFS; shift 2; o=$(mktemp)
for f in "$@"; do declare -a best=(); for ((r=0;r<n;r++)); do for i in ${!cs[@]}; do
  if [ "$(uname)" = Darwin ]; then x=$(perl -e 'alarm 20; exec @ARGV' /usr/bin/time -l ${cs[$i]} $f -o $o -j 1 2>&1 | awk '/instructions retired/{print $1}')
  else x=$(timeout -k 1 20 perf stat -x, -e instructions:u ${cs[$i]} $f -o $o -j 1 2>&1 | awk -F, '/instructions/{print $1}'); fi
  [ -z "${best[$i]}" ] || [ "$x" -lt "${best[$i]}" ] && best[$i]=$x; done; done
  echo "$(basename $f .rs): $(for i in ${!cs[@]}; do awk -v a=${best[0]} -v b=${best[$i]} 'BEGIN{printf "%.1fM (%+.2f%%)  ", b/1e6, (b/a-1)*100}'; done)"; done; rm -f $o

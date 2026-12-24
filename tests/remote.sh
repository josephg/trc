#!/bin/bash
# remote.sh HOST BINS OUT : runs the programs in the directory BINS on HOST by ssh and writes what each prints, then `exit CODE`, to OUT/<name>.
# For tests/target.sh and tests/crates.py with REMOTE=HOST; needs only a Bourne shell, tar and timeout there. HOST may be a server with other work to do:
# one program at a time, at low priority, with limits for time, memory and files; 40 programs per batch, in a directory in the home directory that is
# removed after each batch, whatever happens; no batch if less than 5 GB or 10% is free, or 1 GB less than before the first.
[ $# = 3 ] || { sed -n 2,5p "$0"; exit 2; }
# All go through one connection, which stays for a minute after the last: a server may refuse whoever logs in dozens of times in a row.
one=(-o BatchMode=yes -o ControlMaster=auto -o "ControlPath=/tmp/derust-ssh-%C" -o ControlPersist=60)
set -o pipefail
host=$1 free=0; mkdir -p "$3"; out=$(cd "$3" && pwd); cd "$2" || exit 1
read -r -d '' script <<'R'
free() { df -kP "$HOME" | awk 'NR == 2 { print $4, $4 * 100 / ($3 + $4 + 1) }'; }
set -- $(free) $FREE; if [ "$1" -lt 5242880 ] || [ "${2%.*}" -lt 10 ] || [ "$1" -lt $(($3 - 1048576)) ]; then echo "too little space: $1 KB" >&2; exit 9; fi
d=$(mktemp -d "$HOME/derust-test.XXXXXX") || exit 9; trap 'cd /; rm -rf "$d"' EXIT; trap 'exit 9' HUP INT TERM PIPE
cd "$d" && mkdir bin out tmp && tar xzf - -C bin || exit 9; cd tmp; export TMPDIR="$d/tmp"
ulimit -c 0; ulimit -t 10; ulimit -f 20480; ulimit -v 524288 2>/dev/null
for f in ../bin/*; do n=${f##*/}; { nice -n 20 timeout -k 1 10 "$f" < /dev/null 2>/dev/null; echo $? > ../code; } | head -c 1000000 > "../out/$n"; echo "exit $(cat ../code)" >> "../out/$n"; rm -f "$f"; done
cd ../out && tar czf - .
R
set -- *; [ -e "$1" ] || exit 0
free=$(ssh "${one[@]}" "$host" 'df -kP "$HOME"' | awk 'NR == 2 { print $4 }'); [ "$free" ] || { echo "remote.sh: no answer from the host" >&2; exit 1; }
# tar takes an empty answer for an empty archive, so whether all results came has to be looked at.
all_came() { for name; do [ -s "$out/$name" ] || { echo "remote.sh: no result of $name" >&2; return 1; }; done; }
while [ $# -gt 0 ]; do
  COPYFILE_DISABLE=1 tar czf - "${@:1:40}" | ssh "${one[@]}" "$host" "FREE=$free sh -c $(printf %q "$script")" | tar xzf - -C "$out" && all_came "${@:1:40}" || { echo "remote.sh: a batch failed" >&2; exit 1; }
  shift $(($# < 40 ? $# : 40))
done
